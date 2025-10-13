use anyhow::Result;
use std::error::Error;
use tonic::async_trait;

use crate::{
    config,
    grpc::{IotHubServiceImpl, IotHubServiceLocalImpl},
    iot::{common::v1::RegisteredDevice, data::v1::DeviceDataRequest},
};

#[async_trait]
pub trait IotHubServiceRepo: Send + Sync {
    async fn authenticate_device(&self, device_id: String) -> Result<RegisteredDevice>;
    async fn publish_device_data(&self, req: DeviceDataRequest) -> Result<()>;
    async fn cleanup(&self) -> Result<()>;
}

pub async fn new_iothubservice() -> Result<Box<dyn IotHubServiceRepo>, Box<dyn Error>> {
    let conf = config::get_config();
    if conf.iot_hub_service.is_local {
        let repo = IotHubServiceLocalImpl::new().await?;
        return Ok(Box::new(repo));
    } else {
        // TODO: handle the connection based on the config
        // if conf.iot_hub_service.pool_enabled {
        // } else {
        // }
        let repo = IotHubServiceImpl::new().await?;
        return Ok(Box::new(repo));
    }
    // Err("Hello wait".into())
}
