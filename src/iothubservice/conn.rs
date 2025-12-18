use std::{
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use tonic::{
    Request,
    transport::{Channel, Endpoint},
};

use tokio::{select, sync::RwLock, time};
use tracing::{error, info};

use crate::iot::{
    auth::v1::auth_service_client::AuthServiceClient,
    command::v1::command_service_client::CommandServiceClient, common::v1::HealthCheckRequest,
    data::v1::data_service_client::DataServiceClient,
};

#[derive(Clone)]
pub struct IotHubServiceConn {
    channel: Channel,
    addr: String,
}

impl IotHubServiceConn {
    // Creates a new connection for the given address
    pub async fn connect(addr: &str) -> Result<Self, tonic::transport::Error> {
        let channel = Endpoint::from_shared(addr.to_string())?
            .concurrency_limit(1024)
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
    // auth client to send requests to auth service
    pub async fn get_auth_client(&self) -> Option<AuthServiceClient<Channel>> {
        Some(AuthServiceClient::new(self.channel.clone()))
    }

    // data client to send requests to data service
    pub async fn get_data_client(&self) -> Option<DataServiceClient<Channel>> {
        Some(DataServiceClient::new(self.channel.clone()))
    }

    // commands client to send requests to commands service
    pub async fn get_commands_client(&self) -> Option<CommandServiceClient<Channel>> {
        Some(CommandServiceClient::new(self.channel.clone()))
    }
    // closes all the connects
    pub async fn cleanup(&self) {
        info!("IotHubService connection closed")
    }
}

pub struct IotHubServiceConnPool {
    connections: Arc<RwLock<Vec<IotHubServiceConn>>>,
    last_conn_index: AtomicUsize,
}

impl IotHubServiceConnPool {
    // initiates the connection pool
    pub async fn new(addr: &str, size: usize) -> Result<Arc<Self>, tonic::transport::Error> {
        let mut vec = Vec::with_capacity(size);
        for _ in 0..size {
            match IotHubServiceConn::connect(addr).await {
                Ok(conn) => vec.push(conn),
                Err(e) => {
                    return Err(e);
                }
            }
        }
        let pool = Arc::new(Self {
            connections: Arc::new(RwLock::new(vec)),
            last_conn_index: AtomicUsize::new(0),
        });
        // spawing connections health checker
        tokio::spawn(pool.clone().spawn_health_checker());
        return Ok(pool);
    }

    // channel is the core which holds connection between both services
    async fn get_channel(&self) -> Option<Channel> {
        let conns = self.connections.read().await;
        let len = conns.len();
        if len == 0 {
            return None;
        }
        let idx = self.last_conn_index.fetch_add(1, Ordering::Relaxed) % len;
        Some(conns[idx].channel.clone())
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
    pub async fn spawn_health_checker(self: Arc<Self>) {
        let mut interval = time::interval(Duration::from_secs(30));
        loop {
            select! {
                _ = interval.tick() => {
                    self.check_and_reconnect().await;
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
