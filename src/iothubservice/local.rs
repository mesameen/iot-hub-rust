use anyhow::Result;
use std::error::Error;
use tokio::sync::mpsc;
use tonic::async_trait;

use crate::{
    iot::{
        auth::v1::DeviceAuthResponse,
        command::v1::{StreamCommandsRequest, StreamCommandsResponse, UpdateCommandRequest},
        common::v1::{Command, RegisteredDevice},
        data::v1::DeviceDataRequest,
    },
    iothubservice::IotHubServiceRepo,
};

#[derive(Debug, Default)]
pub struct IotHubServiceLocalImpl;

impl IotHubServiceLocalImpl {
    pub async fn new() -> Result<Self> {
        Ok(Self)
    }
}

#[async_trait]
impl IotHubServiceRepo for IotHubServiceLocalImpl {
    async fn authenticate_device(&self, imei: String) -> Result<DeviceAuthResponse> {
        Ok(DeviceAuthResponse {
            success: true,
            commands: Vec::new(),
            registered_device: Some(RegisteredDevice {
                imei: imei,
                ..Default::default()
            }),
        })
    }
    async fn publish_device_data(&self, _req: DeviceDataRequest) -> Result<()> {
        Ok(())
    }
    async fn cleanup(&self) -> Result<()> {
        Ok(())
    }
    async fn stream_commands(&self, req: StreamCommandsRequest) -> Result<mpsc::Receiver<Command>> {
        let (tx, rx) = mpsc::channel(100);
        Ok(rx)
    }
    async fn update_command(&self, req: UpdateCommandRequest) -> Result<()> {
        Ok(())
    }
}
