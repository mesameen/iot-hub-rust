use std::{collections::HashMap, net::SocketAddr, sync::Arc, time::Duration};

use chrono::{DateTime, Utc};
use tokio::{
    io::AsyncReadExt,
    net::{TcpListener, TcpStream},
    sync::{Mutex, Notify, RwLock, mpsc},
};

use crate::{config, grpc};
use crate::{constants, parsers, service::client};

enum Action {
    connected,
    disconnected,
    active,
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
    iot_hub_service: Arc<Box<dyn grpc::service::IotHubServiceRepo>>,
}

impl IotServer {
    pub fn new(iot_hub_service: Arc<Box<dyn grpc::service::IotHubServiceRepo>>) -> Self {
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
            println!("failed to start the listener. Error: {}", e);
            e
        })?;
        println!("Iot server listening on: {addr}");

        loop {
            // Waits for either new connection request or shutdown signal
            tokio::select! {
                Ok((stream, client_addr)) = listener.accept() => {
                    let notif_clone = notify.clone();
                    let server_clone = Arc::clone(&self);
                    tokio::spawn(async move {
                        if let Err(e) = server_clone.handle_conn(stream, client_addr, notif_clone).await {
                            println!("Error in handling connection: {}", e)
                        }
                    }
                );
                }
                _ = notify.notified() => {
                    println!("shutting down server");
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
        let mut buf = vec![0u8; 4096];
        let mut is_authenticated = false;
        let mut device_id = client_addr.to_string(); // until retrieves device id from data keeps the ip address as device id

        let (mut reader, writer) = stream.into_split();
        let iot_client = Arc::new(client::IotClient {
            device_id: client_addr.to_string(),
            addr: client_addr.to_string(),
            writer: Arc::new(Mutex::new(writer)),
        });

        loop {
            tokio::select! {
                n = reader.read(&mut buf) => {
                    match n {
                        Ok(0) => { // EOF from client
                            println!("Device {} disconnected", device_id);
                            // removing client conn from cache
                            self.disconnect_client(device_id.clone(), "client disconnected".to_string()).await;
                            break;
                        },
                        Ok(n) => { // got data
                            let data = &buf[..n];
                            println!("[{}] {} {:0X?}", device_id, constants::DATA_RECIEVED_ARROW, data);
                            // if it is not authenticated retrieve the device id and authenticate
                            if !is_authenticated {
                                // getting the parser type
                                let parser = match parsers::parser::get_parser_type(data){
                                    Ok(val) => val,
                                    Err(e) => {
                                        println!("getting parser type failed for device id: {}. Error: {}", device_id, e);
                                        break
                                    }
                                };
                                // getting the device id for the authentication
                                match parser.get_device_id(data) {
                                    Ok(val) => {
                                        device_id = val.clone();
                                        self.connect_client(device_id.clone(), Arc::clone(&iot_client)).await;
                                    },
                                    Err(e) => {
                                        println!("Failed to get device id: {}", e);
                                        self.disconnect_client(device_id.clone(), "invalid device_id".to_string()).await;
                                        break
                                    }
                                };
                                println!("[{}] authenticated", device_id);
                                // TODO: Authenticate the device
                                self.iot_hub_service.authenticate_device(device_id.clone()).await?;
                                is_authenticated = true;
                            } else {
                                // TODO: Process the other messages like (heartbeat, data, etc)
                            }
                        },
                        Err(e) => { // read failure
                            println!("Failed to read data from {}, Error: {}", client_addr, e);
                            self.disconnect_client(device_id.clone(), "reading data from device connection failed".to_string()).await;
                            break;
                        }
                    }
                }
                _ = tokio::time::sleep(Duration::from_secs(conf.server.idle_timeout_secs)) => {
                    println!("[{}] is idle for too long, disconnecting", device_id);
                    self.disconnect_client(device_id.clone(), "idle timeout".to_string()).await;
                    break
                },
                _ = notify.notified() => {
                    println!("server stopping, shutting down handler");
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
            action: Action::connected,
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
                action: Action::disconnected,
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
                            Action::active => {
                                // TODO: mark it as active
                            },
                            Action::connected => {
                                println!("[{}] connected", e.device_id)
                            },
                            Action::disconnected => {
                                println!("[{}] disconnected due to {}", e.device_id, e.reason);
                            },
                        }
                    } else {
                        break; // channel closed
                    }
                }
                _ = shutdown_notify.notified() => {
                    println!("[EVENT] Shutting down connection event listener");
                    break;
                }
            }
        }
    }
    pub async fn cleanup(&self) {
        let _ = self.iot_hub_service.cleanup().await;
    }
}
