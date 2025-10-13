use anyhow::Result;
use std::error::Error;
use tonic::async_trait;

use crate::{
    grpc::IotHubServiceRepo,
    iot::{common::v1::RegisteredDevice, data::v1::DeviceDataRequest},
};

#[derive(Debug, Default)]
pub struct IotHubServiceLocalImpl;

impl IotHubServiceLocalImpl {
    pub async fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self)
    }
}

#[async_trait]
impl IotHubServiceRepo for IotHubServiceLocalImpl {
    async fn authenticate_device(&self, device_id: String) -> Result<RegisteredDevice> {
        Ok(RegisteredDevice {
            ..Default::default()
        })
    }
    async fn publish_device_data(&self, req: DeviceDataRequest) -> Result<()> {
        Ok(())
    }
    async fn cleanup(&self) -> Result<()> {
        Ok(())
    }
}
