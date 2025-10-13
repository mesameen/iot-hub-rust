use crate::{
    config,
    grpc::{IotHubServiceConnPool, IotHubServiceRepo},
    iot::{auth::v1::DeviceAuthRequest, common::v1::RegisteredDevice, data::v1::DeviceDataRequest},
};
use anyhow::{Result, anyhow};
use async_trait::async_trait;
use std::error::Error;
use tonic::Request;

pub struct IotHubServiceImpl {
    pool: IotHubServiceConnPool,
}

impl IotHubServiceImpl {
    pub async fn new() -> Result<Self, Box<dyn Error>> {
        let conf = config::get_config();
        let iot_hub_service_conn_pool = IotHubServiceConnPool::new(
            &conf.iot_hub_service.address,
            conf.iot_hub_service.no_of_connections,
        )
        .await?;
        Ok(IotHubServiceImpl {
            pool: iot_hub_service_conn_pool,
        })
    }
}

#[async_trait]
impl IotHubServiceRepo for IotHubServiceImpl {
    async fn authenticate_device(&self, device_id: String) -> Result<RegisteredDevice> {
        // Get a client from pool or return an error if none available
        let mut conn = self
            .pool
            .get_auth_client()
            .await
            .ok_or_else(|| anyhow!("Failed to get auth client from pool"))?;

        // Make an authentication request and wait for response
        let response = conn
            .authenticate_device(Request::new(DeviceAuthRequest {
                deviceid: device_id,
            }))
            .await?;
        // Retrieving the device if not available returning the error
        let device = response
            .into_inner()
            .registered_device
            .ok_or_else(|| anyhow!("Device not found in response"))?;

        Ok(device)
    }
    async fn cleanup(&self) -> Result<()> {
        self.pool.cleanup().await;
        Ok(())
    }
    async fn publish_device_data(&self, req: DeviceDataRequest) -> Result<()> {
        // Get a client from pool or return an error if none available
        let mut conn = self
            .pool
            .get_data_client()
            .await
            .ok_or_else(|| anyhow!("Failed to get data client from pool"))?;
        // Make an authentication request and wait for response
        let response = conn.publish_device_data(Request::new(req)).await?;
        Ok(())
    }
}
