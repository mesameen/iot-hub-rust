use std::sync::Arc;

use tokio::{signal, sync::Notify};

mod cache;
mod config;
mod constants;
mod iothubservice;
mod logger;
mod model;
mod parsers;
mod pubsub;
mod service;
mod util;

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
    let _ = logger::init();

    let cache_repo = Arc::new(cache::new_cache_repo().await?);
    let pubsub_repo = Arc::new(pubsub::new_pubsub_repo().await?);
    let iot_hub_service =
        Arc::new(iothubservice::new(pubsub_repo.clone(), cache_repo.clone()).await?);
    let server = Arc::new(service::IotServer::new(
        iot_hub_service,
        pubsub_repo.clone(),
        cache_repo.clone(),
    ));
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
    // {
    //     let server_clone = server.clone();
    //     let notify_events_clone = shutdown_notify.clone();
    //     // handle the device connections
    //     tokio::spawn(async move {
    //         server_clone
    //             .handle_connection_events(notify_events_clone)
    //             .await;
    //     });
    // }

    // starting the server
    server
        .start(&config.server.address, shutdown_notify.clone())
        .await?;

    Ok(())
}
