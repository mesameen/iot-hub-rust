use std::{sync::Arc, time::Duration};

use tonic::{
    Request,
    transport::{Channel, Endpoint},
};

use tokio::{
    select,
    sync::{Notify, RwLock},
    time,
};
use tracing::{error, info};

use crate::iot::{
    auth::v1::auth_service_client::AuthServiceClient,
    command::v1::command_service_client::CommandServiceClient, common::v1::HealthCheckRequest,
    data::v1::data_service_client::DataServiceClient,
};

#[derive(Clone)]
struct IotHubServiceConn {
    channel: Channel,
    addr: String,
}

impl IotHubServiceConn {
    // Creates a new connection for the given address
    async fn connect_async(addr: &str) -> Result<Self, tonic::transport::Error> {
        let channel = Endpoint::from_shared(addr.to_string())?
            .connect_timeout(Duration::from_secs(5))
            .tcp_keepalive(Some(Duration::from_secs(10)))
            .connect()
            .await?;
        Ok(Self {
            channel,
            addr: addr.to_string(),
        })
    }
    fn connect1(addr: &str) -> Result<Self, Box<dyn std::error::Error>> {
        let rt = tokio::runtime::Runtime::new()?;
        let client = rt.block_on(Self::connect_async(addr))?;
        Ok(client)
    }

    // Creates a new connection for the given address
    async fn connect(addr: &str) -> Result<Self, tonic::transport::Error> {
        let channel = Endpoint::from_shared(addr.to_string())?
            .connect_timeout(Duration::from_secs(5))
            .tcp_keepalive(Some(Duration::from_secs(10)))
            .connect()
            .await?;
        Ok(Self {
            channel,
            addr: addr.to_string(),
        })
    }
    // reconnect reconnects the client
    async fn reconnect(&mut self) -> Result<(), tonic::transport::Error> {
        let conn = Self::connect(&self.addr).await?;
        self.channel = conn.channel;
        Ok(())
    }
    // checks the health by calling the health status
    async fn check_health(&mut self) -> bool {
        let mut client = AuthServiceClient::new(self.channel.clone());
        let req = Request::new(HealthCheckRequest::default());
        match client.health_check(req).await {
            Ok(res) => res.into_inner().ok,
            Err(_) => false,
        }
    }
}

pub struct IotHubServiceConnPool {
    connections: Arc<RwLock<Vec<IotHubServiceConn>>>,
    lastConnIndex: Arc<RwLock<usize>>,
}

impl IotHubServiceConnPool {
    // initiates the connection pool
    pub async fn new(addr: &str, size: usize) -> Result<Self, tonic::transport::Error> {
        let mut vec = Vec::with_capacity(size);
        for _ in 0..size {
            match IotHubServiceConn::connect(addr).await {
                Ok(conn) => vec.push(conn),
                Err(e) => {
                    return Err(e);
                }
            }
        }
        return Ok(Self {
            connections: Arc::new(RwLock::new(vec)),
            lastConnIndex: Arc::new(RwLock::new(0)),
        });
    }

    // channel is the core which holds connection between both services
    async fn get_channel(&self) -> Option<Channel> {
        let conns = self.connections.read().await;
        if conns.is_empty() {
            return None;
        }
        let mut idx = self.lastConnIndex.write().await;
        let chan = conns[*idx].channel.clone();
        *idx = (*idx + 1) % conns.len();
        Some(chan)
    }

    // auth client to send requests to auth service
    pub async fn get_auth_client(&self) -> Option<AuthServiceClient<Channel>> {
        self.get_channel().await.map(AuthServiceClient::new)
    }

    // data client to send requests to data service
    pub async fn get_data_client(&self) -> Option<DataServiceClient<Channel>> {
        self.get_channel().await.map(DataServiceClient::new)
    }

    // commands client to send requests to commands service
    pub async fn get_commands_client(&self) -> Option<CommandServiceClient<Channel>> {
        self.get_channel().await.map(CommandServiceClient::new)
    }

    // health checker to check health of each connection in the pool
    async fn spawn_health_checker(self: Arc<Self>, shutdown: Arc<Notify>) {
        let mut interval = time::interval(Duration::from_secs(30));
        loop {
            select! {
                _ = interval.tick() => {
                    self.check_and_reconnect().await;
                }
                _ = shutdown.notified() => {
                    info!("Connection health checker shutting down gracefully");
                    // self.cleanup().await;
                    break;
                }
            }
        }
    }

    // check the health and reconnects if needed
    async fn check_and_reconnect(&self) {
        let mut conns = self.connections.write().await;
        for conn in conns.iter_mut() {
            if !conn.check_health().await {
                error!("Health check failed, reconnecting");
                let _ = conn.reconnect().await;
            }
        }
    }

    // closes all the connects
    pub async fn cleanup(&self) {
        let mut conns = self.connections.write().await;
        conns.clear();
        info!("All IotHubService connections closed")
    }
}
