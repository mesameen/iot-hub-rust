use crate::{
    config,
    grpc::IotHubServiceConnPool,
    iot::{auth::v1::DeviceAuthRequest, common::v1::RegisteredDevice},
};
use async_trait::async_trait;
use std::error::Error;
use tonic::Request;

#[async_trait]
pub trait IotHubServiceRepo: Send + Sync {
    async fn authenticate_device(
        &self,
        device_id: String,
    ) -> Result<RegisteredDevice, Box<dyn Error>>;
    async fn cleanup(&self) -> Result<(), Box<dyn Error>>;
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

#[derive(Debug, Default)]
pub struct IotHubServiceLocalImpl;

impl IotHubServiceLocalImpl {
    async fn new() -> Result<Self, Box<dyn Error>> {
        Ok(Self)
    }
}

#[async_trait]
impl IotHubServiceRepo for IotHubServiceLocalImpl {
    async fn authenticate_device(
        &self,
        device_id: String,
    ) -> Result<RegisteredDevice, Box<dyn Error>> {
        Ok(RegisteredDevice {
            ..Default::default()
        })
    }
    async fn cleanup(&self) -> Result<(), Box<dyn Error>> {
        Ok(())
    }
}

pub struct IotHubServiceImpl {
    pool: IotHubServiceConnPool,
}

impl IotHubServiceImpl {
    async fn new() -> Result<Self, Box<dyn Error>> {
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
    async fn authenticate_device(
        &self,
        device_id: String,
    ) -> Result<RegisteredDevice, Box<dyn Error>> {
        // Get a client from pool or return an error if none available
        let mut conn = self
            .pool
            .get_auth_client()
            .await
            .ok_or_else(|| "Failed to get auth client from pool")?;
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
            .ok_or_else(|| "Device not found in response")?;

        Ok(device)
    }
    async fn cleanup(&self) -> Result<(), Box<dyn Error>> {
        self.pool.cleanup().await;
        Ok(())
    }
}
