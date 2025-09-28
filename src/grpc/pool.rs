use std::{sync::Arc, time::Duration};

use tonic::transport::{Channel, Endpoint};
use tower::ServiceExt;

use tokio::{
    select,
    sync::{Notify, RwLock},
};

use crate::iot::auth::v1::auth_service_client::AuthServiceClient;

#[derive(Clone)]
struct IotHubServiceConn {
    client: AuthServiceClient<Channel>,
}

impl IotHubServiceConn {
    // Creates a new connection for the given address
    async fn connect(addr: &str) -> Result<Self, tonic::transport::Error> {
        let channel = Endpoint::from_shared(addr.to_string())?
            .connect_timeout(Duration::from_secs(5))
            .tcp_keepalive(Some(Duration::from_secs(10)))
            .connect()
            .await?;
        Ok(Self {
            client: AuthServiceClient::new(channel),
        })
    }
}

pub struct ConnPool {
    connections: Arc<RwLock<Vec<IotHubServiceConn>>>,
}

impl ConnPool {
    async fn new(addr: &str, size: usize) -> Self {
        let mut vec = Vec::with_capacity(size);
        for _ in 0..size {
            if let Ok(conn) = IotHubServiceConn::connect(addr).await {
                vec.push(conn);
            }
        }
        return Self {
            connections: Arc::new(RwLock::new(vec)),
        };
    }

    async fn get_conn(&self) -> Option<IotHubServiceConn> {
        let mut conns = self.connections.write().await;
        if conns.is_empty() {
            return None;
        }
        let conn = conns.remove(0);
        conns.push(conn.clone());
        Some(conn)
    }

    async fn spawn_health_checker(self: Arc<Self>, shutdown: Arc<Notify>) {
        loop {
            select! {
                _ = shutdown.notified() => {
                    println!("Connection health checker shutting down gracefully");
                    self.close();
                }
            }
        }
    }

    async fn check_and_reconnect(&self) {
        let mut conns = self.connections.write().await;
        for i in 0..conns.len() {}
    }
    async fn close(&self) {
        let mut conns = self.connections.write().await;
        conns.clear();
        println!("All IotHubService connections closed")
    }
}
