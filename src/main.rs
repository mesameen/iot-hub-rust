use std::sync::Arc;

use tokio::{signal, sync::Notify};

mod config;
mod constants;
mod grpc;
mod parsers;
mod service;

pub mod iot {
    pub mod auth {
        pub mod v1 {
            tonic::include_proto!("iot.auth.v1");
        }
    }
    pub mod common {
        pub mod v1 {
            tonic::include_proto!("iot.common.v1");
        }
    }
    pub mod data {
        pub mod v1 {
            tonic::include_proto!("iot.data.v1");
        }
    }

    pub mod command {
        pub mod v1 {
            tonic::include_proto!("iot.command.v1");
        }
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = config::get_config();
    // let iot_hub_service_conn_pool = grpc::IotHubServiceConnPool::new(
    //     &config.iot_hub_service.address,
    //     config.iot_hub_service.no_of_connections,
    // )
    // .await?;
    let iot_hub_service = Arc::new(grpc::service::new_iothubservice().await?);
    let server = Arc::new(service::IotServer::new(iot_hub_service));
    let shutdown_notify = Arc::new(Notify::new());

    // Listen for ctrl_c and notify all tasks
    {
        let notify_clone = shutdown_notify.clone();
        tokio::spawn(async move {
            signal::ctrl_c().await.expect("failed to listen to ctrl_c");
            notify_clone.notify_waiters();
        });
    }

    // spawn connection events listener
    {
        let server_clone = server.clone();
        let notify_events_clone = shutdown_notify.clone();
        // handle the device connections
        tokio::spawn(async move {
            server_clone
                .handle_connection_events(notify_events_clone)
                .await;
        });
    }

    // starting the server
    server
        .start(&config.server.address, shutdown_notify.clone())
        .await?;

    Ok(())
}
