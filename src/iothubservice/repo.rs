use anyhow::{Result, anyhow};
use std::sync::Arc;
use tokio::sync::mpsc;
use tonic::async_trait;

use crate::{
    cache::CacheRepo,
    config, constants,
    iot::{
        auth::v1::DeviceAuthResponse,
        command::v1::{StreamCommandsRequest, UpdateCommandRequest},
        common::v1::Command,
        data::v1::DeviceDataRequest,
    },
    iothubservice::{GrpcImpl, IotHubServiceLocalImpl, IotHubServicePersistImpl},
    pubsub::PubSubRepo,
};

#[async_trait]
pub trait IotHubServiceRepo: Send + Sync {
    async fn authenticate_device(&self, imei: String) -> Result<DeviceAuthResponse>;
    async fn publish_device_data(&self, req: DeviceDataRequest) -> Result<()>;
    async fn stream_commands(&self, req: StreamCommandsRequest) -> Result<mpsc::Receiver<Command>>;
    async fn update_command(&self, req: UpdateCommandRequest) -> Result<()>;
    async fn cleanup(&self) -> Result<()>;
}

pub async fn new(
    pubsub_repo: Arc<Box<dyn PubSubRepo>>,
    cache_repo: Arc<Box<dyn CacheRepo>>,
) -> Result<Box<dyn IotHubServiceRepo>> {
    let conf = config::get_config();
    match conf.common.iot_hub_service_name.as_str() {
        constants::LOCAL => {
            let repo = IotHubServiceLocalImpl::new().await?;
            return Ok(Box::new(repo));
        }
        constants::PERSIST => {
            let repo = IotHubServicePersistImpl::new(pubsub_repo, cache_repo).await?;
            return Ok(Box::new(repo));
        }
        constants::GRPC => {
            let repo = GrpcImpl::new().await?;
            return Ok(Box::new(repo));
        }
        other => {
            return Err(anyhow!("unkown iot_hub_service configured: {}", other));
        }
    }
    // if conf.common.iot_hub_service_name == constants::LOCAL {
    //     let repo = IotHubServiceLocalImpl::new().await?;
    //     return Ok(Box::new(repo));
    // } else if conf.common.iot_hub_service_name == constants::PERSIST {
    //     let repo = IotHubServicePersistImpl::new(pubsub_repo, cache_repo).await?;
    //     return Ok(Box::new(repo));
    // } else {
    //     let repo = IotHubServiceImpl::new().await?;
    //     return Ok(Box::new(repo));
    // }
}
