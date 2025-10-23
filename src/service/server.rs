use std::{collections::HashMap, net::SocketAddr, sync::Arc, time::Duration};

use chrono::{DateTime, Utc};
use tokio::{
    io::AsyncReadExt,
    net::{TcpListener, TcpStream},
    sync::{Mutex, Notify, RwLock, mpsc},
};
use tracing::{error, info};

use crate::{
    config, grpc::IotHubServiceRepo, iot::data::v1::DeviceDataRequest, model::DeviceDataType, util,
};
use crate::{constants, parsers, service::client};

enum Action {
    Connected,
    Disconnected,
    Active,
}

pub struct ConnectionEvent {
    device_id: String,
    action: Action,
    reason: String,
    time: DateTime<Utc>,
}

pub struct IotServer {
    clients: Arc<RwLock<HashMap<String, Arc<client::IotClient>>>>,
    events_rec: Arc<Mutex<Option<mpsc::Receiver<ConnectionEvent>>>>, // reciever for connection events
    events_send: mpsc::Sender<ConnectionEvent>,                      // sender for connection events
    iot_hub_service: Arc<Box<dyn IotHubServiceRepo>>,
}

impl IotServer {
    pub fn new(iot_hub_service: Arc<Box<dyn IotHubServiceRepo>>) -> Self {
        // pub fn new() -> Self {
        // TODO: Buffere size should be configurable and choose wisely
        let (events_send, events_rec) = mpsc::channel(100);
        IotServer {
            clients: Arc::new(RwLock::new(HashMap::new())),
            events_rec: Arc::new(Mutex::new(Some(events_rec))),
            events_send,
            iot_hub_service,
        }
    }
    pub async fn start(
        self: Arc<Self>,
        addr: &str,
        notify: Arc<Notify>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let listener = TcpListener::bind(addr).await.map_err(|e| {
            error!("failed to start the listener. Error: {}", e);
            e
        })?;
        info!("Iot server listening on: {addr}");

        loop {
            // Waits for either new connection request or shutdown signal
            tokio::select! {
                Ok((stream, client_addr)) = listener.accept() => {
                    let notif_clone = notify.clone();
                    let server_clone = Arc::clone(&self);
                    tokio::spawn(async move {
                        if let Err(e) = server_clone.handle_conn(stream, client_addr, notif_clone).await {
                            error!("Error in handling connection: {}", e)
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
        mut stream: TcpStream,
        client_addr: SocketAddr,
        notify: Arc<Notify>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let conf = config::get_config();
        let mut buf = vec![0u8; 4096]; // TODO: configure the buffer size read from device
        let mut is_authenticated = false;
        let mut device_id = client_addr.to_string(); // until retrieves device id from data keeps the ip address as device id

        let (mut reader, writer) = stream.into_split();
        let writer = Arc::new(Mutex::new(writer));
        // For continuous listening for data
        loop {
            // blocks until new data pushed by device, connection close, or if there is any error
            tokio::select! {
                // some data sent by device
                n = reader.read(&mut buf) => {
                    match n {
                        Ok(0) => { // EOF from client
                            info!("Device {} disconnected", device_id);
                            // removing client conn from cache
                            self.disconnect_client(device_id.clone(), "client disconnected".to_string()).await;
                            break;
                        },
                        Ok(n) => { // got data
                            let data = &buf[..n];
                            // if it is not authenticated retrieve the device id and authenticate
                            if !is_authenticated {
                                info!("[{}] {} {:0X?}", device_id, constants::DATA_RECIEVED_ARROW, util::encode_hex(data));
                                // getting the parser type
                                let parser = match parsers::get_parser_type(data){
                                    Ok(val) => Arc::new(val),
                                    Err(e) => {
                                        error!("getting parser type failed for device id: {}. Error: {}", device_id, e);
                                        break
                                    }
                                };
                                // getting the device id for the authentication
                                match parser.get_device_id(data) {
                                    Ok(val) => {
                                        device_id = val.clone();
                                    },
                                    Err(e) => {
                                        error!("Failed to get device id: {}", e);
                                        self.disconnect_client(device_id.clone(), "invalid device_id".to_string()).await;
                                        break
                                    }
                                };
                                info!("[{}] authenticated", device_id);
                                // Authenticating the device if there is any issue no need to proceed
                                let device = self.iot_hub_service.authenticate_device(device_id.clone()).await?;
                                // giving the details required to create cache the client
                                let iot_client = Arc::new(client::IotClient {
                                    device_id: device_id.clone(),
                                    addr: client_addr.to_string(),
                                    writer: Arc::clone(&writer),
                                    parser: parser.clone(),
                                    device,
                                });
                                // caching the client once authenticated
                                self.connect_client(device_id.clone(), Arc::clone(&iot_client)).await;
                                if let Ok(ack) = parser.get_ack_response(&DeviceDataType::Login, data) {
                                    // sending ack to device
                                    iot_client.send_to_device(&ack).await.unwrap_or_else(|e|{
                                        error!("[{}] failed to send ACK. Error: {}", device_id, e);
                                    });
                                }
                                is_authenticated = true;
                            } else {
                                // Process the other messages like (login, heartbeat, loation data, etc)
                                let clients = self.clients.read().await;
                                // if client doesn' exists in cache, disconnect
                                let Some(client) = clients.get(&device_id).cloned() else {
                                    error!("[{}] device isn't presents in cache", device_id);
                                    break;
                                };
                                client.info(format!("{} {}", constants::DATA_RECIEVED_ARROW, util::encode_hex(data)));
                                // Check the CRC whether expected the data is recieved or not if not publish it to Corrupted data
                                match client.parser.check_crc(data) {
                                    Ok(true) => {
                                        client.debug(format!("recieved correct data verified with CRC"));
                                    },
                                    Ok(false) => {
                                        client.error(format!("recieved corrupted data. invalid checksum"));
                                        // TODO - need to send the corrupted data to iot-hub-service
                                        continue;
                                    }
                                    Err(e) => {
                                        client.error(format!("failed to check CRC. Error: {}", e));
                                        continue;
                                    }
                                }
                                // once CRC check fine, proceeding to handle the data
                                match client.parser.get_data_type(data) {
                                    Ok(data_type) => match data_type {
                                            // this case data has to be sent for parsing and some devices expects ACK need to handle
                                            DeviceDataType::LocationData => {
                                                // Publishing the location data for parsing to iot-hub-service
                                                match self.iot_hub_service.publish_device_data(DeviceDataRequest{
                                                    registered_device: Some(client.device.clone()),
                                                    data: data.to_vec(),
                                                    ..Default::default()
                                                }).await {
                                                    Ok(_) => {
                                                        client.info("location data published to iot-hub-service".to_string());
                                                    },
                                                    Err(e) => {
                                                        // error!("[{}] failed to publish location data to iot-hub-service. Error: {}", device_id, e);
                                                        client.error(format!("failed to publish location data to iot-hub-service. Error: {}", e));
                                                    }
                                                };
                                                // After publishing succesfully send ack if required so that we're confirming the device we've recieved the data
                                                if let Ok(ack) = client.parser.get_ack_response(&DeviceDataType::LocationData, data) {
                                                    // sending ack to device
                                                    client.send_to_device(&ack).await.unwrap_or_else(|e|{
                                                        client.error(format!("failed to send ACK. Error: {}", e));
                                                    });
                                                }
                                            },
                                            // this case parse the command response data and publish it for further processing
                                            DeviceDataType::CommandResponse => {
                                                info!("It's command response data");
                                                if let Ok(ack) =  client.parser.get_ack_response(&DeviceDataType::CommandResponse,data) {
                                                    // sending ack to device
                                                    client.send_to_device(&ack).await.unwrap_or_else(|e|{
                                                        error!("[{}] failed to send ACK. Error: {}", device_id, e);
                                                    });
                                                }
                                            },
                                            DeviceDataType::Heartbeat => {
                                                if let Ok(ack) = client.parser.get_ack_response(&DeviceDataType::Heartbeat,data) {
                                                    // sending ack to device
                                                    client.send_to_device(&ack).await.unwrap_or_else(|e|{
                                                        error!("[{}] failed to send ACK. Error: {}", device_id, e);
                                                    });
                                                }
                                            },
                                            DeviceDataType::Login => {
                                                if let Ok(ack) = client.parser.get_ack_response(&DeviceDataType::Login,data) {
                                                    // sending ack to device
                                                    client.send_to_device(&ack).await.unwrap_or_else(|e|{
                                                        error!("[{}] failed to send ACK. Error: {}", device_id, e);
                                                    });
                                                }
                                            },
                                        }
                                    Err(_) => {
                                        error!("[{}] sent un supported data type. Data: {:0X?}", device_id, data);
                                        continue;
                                    }
                                }
                            }
                        },
                        Err(e) => { // read failure
                            error!("Failed to read data from {}, Error: {}", client_addr, e);
                            self.disconnect_client(device_id.clone(), "reading data from device connection failed".to_string()).await;
                            break;
                        }
                    }
                }
                // If no data for the cofigured interval from device
                _ = tokio::time::sleep(Duration::from_secs(conf.server.idle_timeout_secs)) => {
                    info!("[{}] is idle for too long, disconnecting", device_id);
                    self.disconnect_client(device_id.clone(), "idle timeout".to_string()).await;
                    break
                },
                // shutdown signal recieved
                _ = notify.notified() => {
                    info!("server stopping, shutting down handler");
                    self.disconnect_client(device_id.clone(), "server shutdown".to_string()).await;
                    break
                }
            }
        }
        Ok(())
    }
    // connect_client adds the client to cache and publishes the connection event
    async fn connect_client(&self, device_id: String, client: Arc<client::IotClient>) {
        let mut clients = self.clients.write().await; // lock the mutex
        clients.insert(device_id.clone(), client);
        drop(clients); // releasing the lock early
        let event = ConnectionEvent {
            device_id,
            action: Action::Connected,
            reason: "client connected".to_string(),
            time: chrono::Utc::now(),
        };
        // publishing to connection channel
        let _ = self.events_send.send(event).await;
    }
    // disonnect_clients removes client connection from cache and publish a disconnect event
    async fn disconnect_client(&self, device_id: String, reason: String) {
        let mut clients = self.clients.write().await;
        let existed = clients.remove(&device_id);
        drop(clients); // release the lock
        if existed.is_some() {
            // Publish the disconnection event
            let event = ConnectionEvent {
                device_id,
                action: Action::Disconnected,
                reason,
                time: chrono::Utc::now(),
            };
            let _ = self.events_send.send(event).await;
        }
    }
    // handle_connection_events handles the connection events
    pub async fn handle_connection_events(self: Arc<Self>, shutdown_notify: Arc<Notify>) {
        // Take the reciever once
        let mut events = {
            let mut guard = self.events_rec.lock().await;
            guard.take().expect("Reciever already taken")
        };
        // keep on listening for either for events or shutdown event
        loop {
            tokio::select! {
                event = events.recv() => {
                    if let Some(e) = event {
                        match e.action {
                            Action::Active => {
                                // TODO: mark it as active
                            },
                            Action::Connected => {
                                info!("[{}] connected", e.device_id)
                            },
                            Action::Disconnected => {
                                info!("[{}] disconnected due to {}", e.device_id, e.reason);
                            },
                        }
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
        let _ = self.iot_hub_service.cleanup().await;
    }
}
