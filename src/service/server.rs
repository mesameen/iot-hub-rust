use std::{
    collections::HashMap,
    net::SocketAddr,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use chrono::Utc;
use tokio::{
    io::AsyncReadExt,
    net::{TcpListener, TcpStream},
    select,
    sync::{Mutex, Notify, RwLock, mpsc},
    time::sleep,
};
use tracing::{error, info};

use crate::{
    cache::CacheRepo,
    config,
    iot::common::v1::RegisteredDevice,
    iothubservice,
    model::{
        self, ClientInfo, CommandInfo, ConnectionAction, FromDeviceDataType, ToDeviceDataType,
    },
    parsers::TeltonikaParser,
    pubsub::PubSubRepo,
    service::client::IotClient,
};
use crate::{constants, iothubservice::IotHubServiceRepo, util};
use crate::{parsers, service::client};
use anyhow::Result;

pub struct IotServer {
    clients: Arc<RwLock<HashMap<String, Arc<client::IotClient>>>>,
    conn_events_rec: Arc<Mutex<Option<mpsc::Receiver<model::ConnectionEvent>>>>, // reciever for connection events
    conn_events_send: mpsc::Sender<model::ConnectionEvent>, // sender for connection events
    iot_hub_service: Arc<Box<dyn IotHubServiceRepo>>,
    pubsub_repo: Arc<Box<dyn PubSubRepo>>,
    cache_repo: Arc<Box<dyn CacheRepo>>,
}

impl IotServer {
    // cache_repo: Arc<Box<dyn CacheRepo>>, pubsub_repo: Arc<Box<dyn PubSubRepo>>
    pub fn new(
        iot_hub_service: Arc<Box<dyn IotHubServiceRepo>>,
        pubsub_repo: Arc<Box<dyn PubSubRepo>>,
        cache_repo: Arc<Box<dyn CacheRepo>>,
    ) -> Self {
        // TODO: Buffere size should be configurable and choose wisely
        let (conn_events_send, conn_events_rec) = mpsc::channel(100);
        IotServer {
            clients: Arc::new(RwLock::new(HashMap::new())),
            conn_events_rec: Arc::new(Mutex::new(Some(conn_events_rec))),
            conn_events_send,
            iot_hub_service,
            pubsub_repo,
            cache_repo,
        }
    }
    pub async fn start(
        self: Arc<Self>,
        addr: &str,
        notify: Arc<Notify>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let conf = config::get_config();
        let listener = TcpListener::bind(addr).await.map_err(|e| {
            error!("failed to start the listener. Error: {}", e);
            e
        })?;
        info!("Iot server listening on: {addr}");
        // Starting commands handler
        {
            let server_clone = self.clone();
            let notify_clone = notify.clone();
            tokio::spawn(async move {
                if let Err(e) = server_clone.handle_commands(notify_clone).await {
                    error!("Commands handler existed with error: {}", e);
                }
            });
        }
        // spawn connection events listener
        {
            let server_clone = Arc::clone(&self);
            let notify_clone = Arc::clone(&notify);
            // handle the device connections
            tokio::spawn(async move {
                server_clone.handle_connection_events(notify_clone).await;
            });
        }

        // Listening for incoming device connections forever
        loop {
            // Waits for either new connection request or shutdown signal
            tokio::select! {
                Ok((stream, client_addr)) = listener.accept() => {
                    // Rate limit number of device connections
                    if self.clients.read().await.len() as u64 > conf.server.max_clients {
                        error!("{} maximum allowed connections count reached.", conf.server.max_clients);
                        continue
                    }
                    let notif_clone = notify.clone();
                    let server_clone = Arc::clone(&self);
                    tokio::spawn(async move {
                        if let Err(e) = server_clone.handle_conn(stream, client_addr, notif_clone).await {
                            error!("Error in handling device connection: {}", e)
                        }
                    }
                );
                }
                _ = notify.notified() => {
                    info!("shutting down server");
                    self.cleanup().await;
                    break
                }
            }
        }
        Ok(())
    }
    async fn handle_conn(
        &self,
        stream: TcpStream,
        client_addr: SocketAddr,
        notify: Arc<Notify>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let conf = config::get_config();
        let mut buf = vec![0u8; 4096]; // TODO: configure the buffer size read from device
        let mut is_authenticated = false;
        let mut imei = client_addr.to_string(); // until retrieves device id from data keeps the ip address as device id

        let (mut reader, writer) = stream.into_split();
        let writer = Arc::new(Mutex::new(writer));
        let iot_hub_service =
            Arc::new(iothubservice::new(self.pubsub_repo.clone(), self.cache_repo.clone()).await?);

        // Initializing dummy client until authenticates and finds original
        let mut client = IotClient::new(
            "".to_string(),
            client_addr.to_string(),
            Arc::clone(&writer),
            Arc::new(Box::new(TeltonikaParser::new())),
            RegisteredDevice {
                ..Default::default()
            },
            iot_hub_service.clone(),
        );
        // For continuous listening for data
        loop {
            // blocks until new data pushed by device, connection close, or if there is any error
            tokio::select! {
                // some data sent by device
                n = reader.read(&mut buf) => {
                    match n {
                        Ok(0) => { // EOF from client
                            // removing client conn from cache
                            self.disconnect_client(imei.clone(), "client closed connection".to_string()).await;
                            break;
                        },
                        Ok(n) => { // got data
                            let data = &buf[..n];
                            // if it is not authenticated retrieve the device id and authenticate
                            if !is_authenticated {
                                info!("[{}] {} {:0X?}", imei, constants::DATA_RECIEVED_ARROW, util::encode_hex(data));
                                // getting the parser type
                                let parser = match parsers::get_parser_type(data){
                                    Ok(val) => Arc::new(val),
                                    Err(e) => {
                                        error!("getting parser type failed for device id: {}, data: {:?} Error: {}", imei, util::encode_hex(data), e);
                                        break
                                    }
                                };
                                // getting the device id for the authentication
                                match parser.get_imei(data) {
                                    Ok(val) => {
                                        imei = val.clone();
                                    },
                                    Err(e) => {
                                        error!("Failed to get device id: {}", e);
                                        self.disconnect_client(imei.clone(), "invalid imei".to_string()).await;
                                        break
                                    }
                                };
                                // Authenticating the device if there is any issue no need to proceed
                                // let auth_res = self.iot_hub_service.authenticate_device(imei.clone()).await?;
                                let auth_res = iot_hub_service.authenticate_device(imei.clone()).await?;
                                let Some(device) = auth_res.registered_device else {
                                    error!("Device not found in auth response");
                                    break;
                                };
                                // giving the details required to create cache of the clients
                                let iot_client = IotClient::new(
                                    imei.clone(),
                                    client_addr.to_string(),
                                    Arc::clone(&writer),
                                    parser.clone(),
                                    device.clone(),
                                    iot_hub_service.clone(),
                                );
                                // updating the global client to the connection, so no need to fetch from client's map for every data later
                                client = Arc::clone(&iot_client);

                                // caching the client once authenticated
                                self.connect_client(imei.clone(), Arc::clone(&iot_client)).await;
                                let iot_client_clone_1 = Arc::clone(&iot_client);
                                let iot_client_clone_2 = Arc::clone(&iot_client);
                                // some devices doesn't have any login kind and sends direct data like Ruptela
                                if parser.get_parser_info().has_login_support {
                                    match parser.get_device_response(&FromDeviceDataType::Login, data) {
                                        Ok(ack) => {
                                            // sending ack to device
                                            iot_client.send_to_device(ToDeviceDataType::LoginAck, &ack.data).await.unwrap_or_else(|e|{
                                                iot_client.error(format!("failed to send ACK. Error: {}", e));
                                            });
                                            // if there are nay subscriptions, will be sent to device after some time
                                            tokio::spawn(async move {
                                                sleep(Duration::from_millis(500)).await;
                                                for sub in ack.subscriptions {
                                                    iot_client_clone_1.send_to_device(ToDeviceDataType::SubscriptionRequest, &sub).await.unwrap_or_else(|e|{
                                                        iot_client.error(format!("failed to send ACK. Error: {}", e));
                                                    })
                                                }
                                            });
                                        }
                                        Err(e) => iot_client.error(format!("failed to send ACK for login request. Error: {}", e))
                                    };
                                } else {
                                    // consider this data as location data and proceed
                                    let Ok(_) = client.process_device_data(data).await else {
                                        break;
                                    };
                                }
                                // Enqueue if any initial commands and run as non blocker to send all commands one after another
                                let commands = auth_res.commands;
                                if !commands.is_empty() {
                                    tokio::spawn(async move {
                                        for cmd in commands {
                                            if let Ok(cmd_data) = parser.get_command(cmd.clone()) {
                                                iot_client_clone_2.enqueue_command(CommandInfo { data: cmd_data, command: cmd, sent_at: None }).await;
                                            }
                                        }
                                    });
                                }
                                is_authenticated = true;
                            } else {
                                // process the device data further like sending downstreams etc
                                let Ok(_) = client.process_device_data(data).await else {
                                    break;
                                };
                            }
                        },
                        Err(e) => { // read failure
                            error!("Failed to read data from {}, Error: {}", client_addr, e);
                            self.disconnect_client(imei.clone(), "reading data from device connection failed".to_string()).await;
                            break;
                        }
                    }
                }
                // If no data for the cofigured interval from device
                _ = tokio::time::sleep(Duration::from_secs(conf.server.idle_timeout_secs)) => {
                    info!("[{}] is idle for too long, disconnecting", imei);
                    self.disconnect_client(imei.clone(), "idle timeout".to_string()).await;
                    break
                },
                // shutdown signal recieved
                _ = notify.notified() => {
                    info!("server stopping, shutting down handler");
                    self.disconnect_client(imei.clone(), "server shutdown".to_string()).await;
                    break
                }
            }
        }
        Ok(())
    }
    // async fn handle_conn(
    //     &self,
    //     stream: TcpStream,
    //     client_addr: SocketAddr,
    //     notify: Arc<Notify>,
    // ) -> Result<(), Box<dyn std::error::Error>> {
    //     let conf = config::get_config();
    //     let mut buf = vec![0u8; 4096]; // TODO: configure the buffer size read from device
    //     let mut is_authenticated = false;
    //     let mut imei = client_addr.to_string(); // until retrieves device id from data keeps the ip address as device id

    //     let (mut reader, writer) = stream.into_split();
    //     let writer = Arc::new(Mutex::new(writer));
    //     let iot_hub_service =
    //         Arc::new(iothubservice::new(self.pubsub_repo.clone(), self.cache_repo.clone()).await?);

    //     // Initializing dummy client until authenticates and finds original
    //     let mut client = IotClient::new(
    //         "".to_string(),
    //         client_addr.to_string(),
    //         Arc::clone(&writer),
    //         Arc::new(Box::new(TeltonikaParser::new())),
    //         RegisteredDevice {
    //             ..Default::default()
    //         },
    //         iot_hub_service.clone(),
    //     );
    //     // For continuous listening for data
    //     loop {
    //         // blocks until new data pushed by device, connection close, or if there is any error
    //         tokio::select! {
    //             // some data sent by device
    //             n = reader.read(&mut buf) => {
    //                 match n {
    //                     Ok(0) => { // EOF from client
    //                         // removing client conn from cache
    //                         self.disconnect_client(imei.clone(), "client closed connection".to_string()).await;
    //                         break;
    //                     },
    //                     Ok(n) => { // got data
    //                         let data = &buf[..n];
    //                         // if it is not authenticated retrieve the device id and authenticate
    //                         if !is_authenticated {
    //                             info!("[{}] {} {:0X?}", imei, constants::DATA_RECIEVED_ARROW, util::encode_hex(data));
    //                             // getting the parser type
    //                             let parser = match parsers::get_parser_type(data){
    //                                 Ok(val) => Arc::new(val),
    //                                 Err(e) => {
    //                                     error!("getting parser type failed for device id: {}, data: {:?} Error: {}", imei, util::encode_hex(data), e);
    //                                     break
    //                                 }
    //                             };
    //                             // getting the device id for the authentication
    //                             match parser.get_imei(data) {
    //                                 Ok(val) => {
    //                                     imei = val.clone();
    //                                 },
    //                                 Err(e) => {
    //                                     error!("Failed to get device id: {}", e);
    //                                     self.disconnect_client(imei.clone(), "invalid imei".to_string()).await;
    //                                     break
    //                                 }
    //                             };
    //                             // Authenticating the device if there is any issue no need to proceed
    //                             let auth_res = iot_hub_service.authenticate_device(imei.clone()).await?;
    //                             let Some(device) = auth_res.registered_device else {
    //                                 error!("Device not found in auth response");
    //                                 break;
    //                             };
    //                             // giving the details required to create cache of the clients
    //                             let iot_client = IotClient::new(
    //                                 imei.clone(),
    //                                 client_addr.to_string(),
    //                                 Arc::clone(&writer),
    //                                 parser.clone(),
    //                                 device.clone(),
    //                                 iot_hub_service.clone(),
    //                             );
    //                             // updating the global client to the connection, so no need to fetch from map for every data later
    //                             client = Arc::clone(&iot_client);

    //                             // caching the client once authenticated
    //                             self.connect_client(imei.clone(), Arc::clone(&iot_client)).await;
    //                             let iot_client_clone_1 = Arc::clone(&iot_client);
    //                             let iot_client_clone_2 = Arc::clone(&iot_client);
    //                             match parser.get_ack_response(&FromDeviceDataType::Login, data) {
    //                                 Ok(ack) => {
    //                                     // sending ack to device
    //                                     iot_client.send_to_device(ToDeviceDataType::LoginAck, &ack.data).await.unwrap_or_else(|e|{
    //                                         iot_client.error(format!("failed to send ACK. Error: {}", e));
    //                                     });
    //                                     // if there are nay subscriptions, will be sent to device after some time
    //                                     tokio::spawn(async move {
    //                                         sleep(Duration::from_secs(1)).await;
    //                                         for sub in ack.subscriptions {
    //                                             iot_client_clone_1.send_to_device(ToDeviceDataType::SubscriptionRequest, &sub).await.unwrap_or_else(|e|{
    //                                                 iot_client.error(format!("failed to send ACK. Error: {}", e));
    //                                             })
    //                                         }
    //                                     });
    //                                 }
    //                                 Err(e) => iot_client.error(format!("failed to send ACK for login request. Error: {}", e))
    //                             };
    //                             // Enqueue if any initial commands and run as non blocker to empty all commands one after another
    //                             let commands = auth_res.commands;
    //                             if !commands.is_empty() {
    //                                 tokio::spawn(async move {
    //                                     for cmd in commands {
    //                                         if let Ok(cmd_data) = parser.get_command(cmd.clone()) {
    //                                             iot_client_clone_2.enqueue_command(CommandInfo { data: cmd_data, command: cmd, sent_at: None }).await;
    //                                         }
    //                                     }
    //                                 });
    //                             }
    //                             is_authenticated = true;
    //                         } else {
    //                             // Process the other messages like (login, heartbeat, loation data, etc)
    //                             // let clients = self.clients.read().await;
    //                             // if client doesn' exists in cache, disconnect
    //                             // let Some(client) = self.clients.get(&imei) else {
    //                             //     error!("[{}] device isn't presents in cache", imei);
    //                             //     break;
    //                             // };
    //                             client.info(format!("{} {}", constants::DATA_RECIEVED_ARROW, util::encode_hex(data)));
    //                             // Check the CRC whether expected the data is recieved or not if not publish it to Corrupted data
    //                             match client.parser.check_crc(data) {
    //                                 Ok(true) => {
    //                                     // client.info(format!("recieved correct data verified with CRC"));
    //                                 },
    //                                 Ok(false) => {
    //                                     client.error(format!("recieved corrupted data. invalid checksum"));
    //                                     // TODO - need to send the corrupted data to iot-hub-service
    //                                     continue;
    //                                 }
    //                                 Err(e) => {
    //                                     client.error(format!("failed to check CRC. Error: {}", e));
    //                                     continue;
    //                                 }
    //                             }
    //                             // once CRC check fine, proceeding to handle the data
    //                             match client.parser.get_data_type(data) {
    //                                 Ok(data_type) => match data_type {
    //                                         // this case data has to be sent for parsing and some devices expects ACK need to handle
    //                                         FromDeviceDataType::LocationData => {
    //                                             // match self.iot_hub_service.publish_device_data(DeviceDataRequest{
    //                                             match client.iot_hub_service.publish_device_data(DeviceDataRequest{
    //                                             registered_device: Some(client.device.clone()),
    //                                                 data: data.to_vec(),
    //                                                 listener_datetime_ms: Utc::now().timestamp_millis(),
    //                                                 ..Default::default()
    //                                             }).await {
    //                                                 Ok(_) => {
    //                                                     client.debug("location data published to iot-hub-service".to_string());
    //                                                 },
    //                                                 Err(e) => {
    //                                                     client.error(format!("failed to publish location data to iot-hub-service. Error: {}", e));
    //                                                     continue;
    //                                                 }
    //                                             };
    //                                             // After publishing succesfully send ack if required so that we're confirming the device we've recieved the data
    //                                             if let Ok(ack) = client.parser.get_ack_response(&FromDeviceDataType::LocationData, data) {
    //                                                 // sending ack to device
    //                                                 client.send_to_device(ToDeviceDataType::LocationDataAck, &ack.data).await.unwrap_or_else(|e|{
    //                                                     client.error(format!("failed to send ACK. Error: {}", e));
    //                                                 });
    //                                             }
    //                                         },
    //                                         FromDeviceDataType::SubscriptionResponse => {
    //                                             if let Err(e) = client.parser.handle_subscription_response(data) {
    //                                                 client.error(format!("failed to handle subscription. Error: {}", e));
    //                                             }
    //                                         },
    //                                         // this case parse the command response data and publish it for further processing
    //                                         FromDeviceDataType::CommandResponse => {
    //                                             match client.parser.get_command_response(data) {
    //                                                 Ok(msg) => {
    //                                                     // TODO: publish the command response to iot-hub-service along with entire command
    //                                                     if let Some(current_command) = client.get_current_command().await {
    //                                                         if let Some(cmd_ellapsed_time) = current_command.sent_at {
    //                                                             client.info(format!("Command response from device: {}. Time took for response: {:?}", msg, cmd_ellapsed_time.elapsed()));
    //                                                         } else {
    //                                                             client.info(format!("Command response from device: {}", msg));
    //                                                         }
    //                                                         let mut cmd = current_command.clone();
    //                                                         cmd.command.response = msg;
    //                                                         // Update the command response to iot-hub-service
    //                                                         // match self.iot_hub_service.update_command(UpdateCommandRequest{
    //                                                         match client.iot_hub_service.update_command(UpdateCommandRequest{
    //                                                             command: Some(cmd.command),
    //                                                             ..Default::default()
    //                                                         }).await {
    //                                                             Ok(_) => client.info("updated the command response".to_string()),
    //                                                             Err(e) => client.error(format!("Failed to update command reponse. Error: {}", e)),
    //                                                         }
    //                                                     };
    //                                                     // updating recieved the response to allow to send further command
    //                                                     client.on_command_response().await;
    //                                                 },
    //                                                 Err(e) =>{
    //                                                     client.error(format!("failed to get command response from data. Error: {}", e));
    //                                                 }
    //                                             }
    //                                         },
    //                                         FromDeviceDataType::Heartbeat => {
    //                                             if let Ok(ack) = client.parser.get_ack_response(&FromDeviceDataType::Heartbeat,data) {
    //                                                 // sending ack to device
    //                                                 client.send_to_device(ToDeviceDataType::HeartbeatAck, &ack.data).await.unwrap_or_else(|e|{
    //                                                     // error!("[{}] failed to send ACK. Error: {}", imei, e);
    //                                                     client.error(format!("failed to send ACK. Error: {}", e));
    //                                                 });
    //                                             }
    //                                         },
    //                                         FromDeviceDataType::Login => {
    //                                             if let Ok(ack) = client.parser.get_ack_response(&FromDeviceDataType::Login,data) {
    //                                                 // sending ack to device
    //                                                 client.send_to_device(ToDeviceDataType::LoginAck, &ack.data).await.unwrap_or_else(|e|{
    //                                                     client.error(format!("failed to send ACK. Error: {}", e));
    //                                                     // error!("[{}] failed to send ACK. Error: {}", imei, e);
    //                                                 });
    //                                             }
    //                                         },
    //                                     }
    //                                 Err(_) => {
    //                                     // error!("[{}] sent un supported data type. Data: {:0X?}", imei, data);
    //                                     client.error(format!("sent un supported data type. Data: {:0X?}", util::encode_hex(data)));
    //                                     continue;
    //                                 }
    //                             }
    //                         }
    //                     },
    //                     Err(e) => { // read failure
    //                         error!("Failed to read data from {}, Error: {}", client_addr, e);
    //                         self.disconnect_client(imei.clone(), "reading data from device connection failed".to_string()).await;
    //                         break;
    //                     }
    //                 }
    //             }
    //             // If no data for the cofigured interval from device
    //             _ = tokio::time::sleep(Duration::from_secs(conf.server.idle_timeout_secs)) => {
    //                 info!("[{}] is idle for too long, disconnecting", imei);
    //                 self.disconnect_client(imei.clone(), "idle timeout".to_string()).await;
    //                 break
    //             },
    //             // shutdown signal recieved
    //             _ = notify.notified() => {
    //                 info!("server stopping, shutting down handler");
    //                 self.disconnect_client(imei.clone(), "server shutdown".to_string()).await;
    //                 break
    //             }
    //         }
    //     }
    //     Ok(())
    // }
    async fn handle_commands(&self, shutdown_notify: Arc<Notify>) -> Result<()> {
        let mut commands_rec_chan = self.pubsub_repo.stream_commands().await?;
        loop {
            select! {
                Some(cmd) = commands_rec_chan.recv() => {
                    // if let Some(client) = self.clients.get(&cmd.imei) {
                    let clients = self.clients.read().await;
                    if let Some(client) = clients.get(&cmd.imei).cloned() {
                        if let Ok(cmd_data) = client.parser.get_command(cmd.clone()) {
                                client.enqueue_command(CommandInfo { data: cmd_data, command: cmd, sent_at: None }).await;
                            }
                        } else {
                            error!("{} isn't connected to listener so ignoring the command. cmd: {}", cmd.imei, cmd.data);
                        }
                    }
                _ = shutdown_notify.notified() => {
                    info!("shutting down commands handler");
                    break;
                }
            }
        }
        Ok(())
    }
    // connect_client adds the client to cache and publishes the connection event
    async fn connect_client(&self, imei: String, client: Arc<client::IotClient>) {
        let mut clients = self.clients.write().await; // lock the mutex
        clients.insert(imei.clone(), client.clone());
        info!(
            "Active connections: {} after {} connected",
            clients.len(),
            imei
        );
        drop(clients); // releasing the lock early
        // info!("Active connections: {}", self.clients.len());
        let event = model::ConnectionEvent {
            imei,
            addr: client.addr.clone(),
            action: ConnectionAction::Connected,
            time: Utc::now().timestamp_millis(),
            ..Default::default()
        };
        // publishing to connection channel
        let _ = self.conn_events_send.send(event).await;
    }
    // disonnect_clients removes client connection from cache and publish a disconnect event
    async fn disconnect_client(&self, imei: String, reason: String) {
        let conf = config::get_config();
        let mut clients = self.clients.write().await;
        let mut client_info = ClientInfo::default();
        if let Some(client) = clients.remove(&imei) {
            client_info = ClientInfo {
                imei: imei.clone(),
                addr: client.addr.clone(),
                connected_at: client_info.connected_at,
                disconnected_at: Utc::now().timestamp_millis() as u64,
                duration: (Utc::now().timestamp_millis() - client_info.connected_at as i64) as u32,
                reason: reason.clone(),
                recv: client.recv.load(Ordering::Relaxed) as u32,
                sent: client.sent.load(Ordering::Relaxed) as u32,
                listener: conf.common.pod_name.clone(),
            };
            client.cleanup().await;
            // let _ = client.close_commands_waiter().await;
            drop(client);
        }
        info!(
            "Active connections: {} after {} disconnected with reason: {}",
            clients.len(),
            imei,
            reason
        );
        // release the lock
        drop(clients);
        // Publish the disconnection event
        let event = model::ConnectionEvent {
            imei,
            action: ConnectionAction::Disconnected,
            time: Utc::now().timestamp_millis(),
            client_info: Some(client_info),
            ..Default::default()
        };
        let _ = self.conn_events_send.send(event).await;
    }
    // handle_connection_events handles the connection events
    pub async fn handle_connection_events(self: Arc<Self>, shutdown_notify: Arc<Notify>) {
        // Take the reciever once
        let mut events = {
            let mut guard = self.conn_events_rec.lock().await;
            guard.take().expect("Reciever already taken")
        };
        // keep on listening either for events or shutdown signal
        loop {
            tokio::select! {
                event = events.recv() => {
                    if let Some(e) = event {
                        // TODO: push events to iot-hub-service
                        // match e.action {
                        //     Action::Active => {
                        //         // TODO: mark it as active
                        //     },
                        //     Action::Connected => {
                        //         info!("[{}] connected", e.imei)
                        //     },
                        //     Action::Disconnected => {
                        //         info!("[{}] disconnected due to {}", e.imei, e.reason);
                        //     },
                        // }
                    } else {
                        break; // channel closed
                    }
                }
                _ = shutdown_notify.notified() => {
                    info!("[EVENT] Shutting down connection event listener");
                    break;
                }
            }
        }
    }
    pub async fn cleanup(&self) {
        // let _ = self.iot_hub_service.cleanup().await;
    }
}
