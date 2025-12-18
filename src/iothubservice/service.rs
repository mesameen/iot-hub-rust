use crate::{
    config,
    iot::{
        auth::v1::{DeviceAuthRequest, DeviceAuthResponse},
        command::v1::{StreamCommandsRequest, UpdateCommandRequest},
        common::v1::Command,
        data::v1::DeviceDataRequest,
    },
    iothubservice::{IotHubServiceConn, IotHubServiceConnPool, IotHubServiceRepo},
};
use anyhow::{Result, anyhow};
use std::sync::Arc;
use tokio::sync::mpsc;
use tokio_stream::StreamExt;
use tonic::{Request, async_trait};
use tracing::error;

pub struct GrpcImpl {
    // pool: Arc<IotHubServiceConnPool>,
    pool: Arc<IotHubServiceConn>,
}

impl GrpcImpl {
    pub async fn new() -> Result<Self> {
        let conf = config::get_config();
        // let iot_hub_service_conn_pool = IotHubServiceConnPool::new(
        //     &conf.iot_hub_service.address,
        //     conf.iot_hub_service.no_of_connections,
        // )
        // .await?;
        let iot_hub_service_conn_pool =
            IotHubServiceConn::connect(&conf.iot_hub_service.address).await?;
        Ok(GrpcImpl {
            // pool: iot_hub_service_conn_pool,
            pool: Arc::new(iot_hub_service_conn_pool),
        })
    }
}

#[async_trait]
impl IotHubServiceRepo for GrpcImpl {
    async fn authenticate_device(&self, imei: String) -> Result<DeviceAuthResponse> {
        // Get a client from pool or return an error if none available
        let mut conn = self
            .pool
            .get_auth_client()
            .await
            .ok_or_else(|| anyhow!("Failed to get auth client from pool"))?;
        let conf = config::get_config();
        // Make an authentication request and wait for response
        let response = conn
            .authenticate_device(Request::new(DeviceAuthRequest {
                imei: imei,
                listener_name: conf.common.pod_name.clone(),
            }))
            .await?;
        // Retrieving the device if not available returning the error
        // let device = response
        //     .into_inner()
        //     .registered_device
        //     .ok_or_else(|| anyhow!("Device not found in response"))?;

        Ok(response.into_inner())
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
        let _response = conn.publish_device_data(Request::new(req)).await?;
        Ok(())
    }
    async fn stream_commands(&self, req: StreamCommandsRequest) -> Result<mpsc::Receiver<Command>> {
        // commands channel retrieves from stream
        let (tx, rx) = mpsc::channel(100);
        let mut conn = self
            .pool
            .get_commands_client()
            .await
            .ok_or_else(|| anyhow!("Failed to get the commands client from pool"))?;
        let mut stream = match conn.stream_commands(req).await {
            Ok(res) => res.into_inner(),
            Err(e) => {
                return Err(anyhow!(
                    "Failed to connect to commands stream. Error: {}",
                    e
                ));
            }
        };
        // spawning a routine to unblock the waiting
        tokio::spawn(async move {
            while let Some(response) = stream.next().await {
                match response {
                    Ok(cmd_resp) => {
                        // TODO: send to device queue or dispatcher
                        for cmd in cmd_resp.commands {
                            if let Err(e) = tx.send(cmd).await {
                                error!("Failed to send commands to channel. Error: {}", e);
                            }
                        }
                    }
                    Err(e) => {
                        error!("Failed to stream commands. Error: {}", e);
                        break;
                    }
                }
            }
        });
        Ok(rx)
    }
    async fn update_command(&self, req: UpdateCommandRequest) -> Result<()> {
        // Get a client from pool or return an error if none available
        let mut conn = self
            .pool
            .get_commands_client()
            .await
            .ok_or_else(|| anyhow!("Failed to get command client from pool"))?;
        // Make an authentication request and wait for response
        let _response = conn.update_command(Request::new(req)).await?;
        Ok(())
    }
}
