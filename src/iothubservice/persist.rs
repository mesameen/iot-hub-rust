use anyhow::{Result, anyhow};
use std::{error::Error, sync::Arc};
use tokio::sync::mpsc;
use tonic::async_trait;

use crate::{
    cache::CacheRepo,
    config,
    iot::{
        auth::v1::DeviceAuthResponse,
        command::v1::{StreamCommandsRequest, StreamCommandsResponse, UpdateCommandRequest},
        common::v1::{Command, RegisteredDevice},
        data::v1::{DeviceDataRequest, DeviceDataResponse},
    },
    iothubservice::IotHubServiceRepo,
    pubsub::PubSubRepo,
    util,
};
use tracing::{error, info};

#[derive(Debug)]
pub struct IotHubServicePersistImpl {
    pubsub_repo: Arc<Box<dyn PubSubRepo>>,
    cache_repo: Arc<Box<dyn CacheRepo>>,
}

impl IotHubServicePersistImpl {
    pub async fn new(
        pubsub_repo: Arc<Box<dyn PubSubRepo>>,
        cache_repo: Arc<Box<dyn CacheRepo>>,
    ) -> Result<Self> {
        Ok(Self {
            cache_repo,
            pubsub_repo,
        })
    }
}

#[async_trait]
impl IotHubServiceRepo for IotHubServicePersistImpl {
    async fn authenticate_device(&self, imei: String) -> Result<DeviceAuthResponse> {
        info!("Requested device {} to authenticate", &imei);
        // Retrieving the device from cache
        let device = self.cache_repo.authenticate_device(&imei).await?;
        // else {
        //     error!("[{}] isn't registered", req_imei);
        //     return Status::unauthenticated(format!("Device isn't registered"));
        // };
        // Retrieving device from DB
        // let device = self
        //     .db_repo
        //     .authenticate_device(req_imei)
        //     .await
        //     .map_err(|e| {
        //         error!(
        //             "Failed to retrieve device {} from DB. Error: {:?}",
        //             req_imei, e
        //         );
        //         Status::internal(format!("Failed to retrieve device from DB"))
        //     })?;
        // // Cache device info for later fetching directly from cache
        // let _ = self.cache_repo.register_device(device.clone()).await;
        // let mut commands = Vec::new();
        // commands.push(Command{
        //     imei: req_imei.to_string(),
        //     data: "getinfo".to_string(),
        //     is_response_required: true
        // });
        // commands.push(Command{
        //     imei: req_imei.to_string(),
        //     data: "getinfo".to_string(),
        //     is_response_required: true
        // });

        // retrieve the pending commands
        let commands = self
            .cache_repo
            .get_device_commands(imei.to_string())
            .await
            .unwrap_or_else(|e| {
                error!("Failed to get device pending commands: Error: {:?}", e);
                Vec::new()
            });
        let conf = config::get_config();
        // update the connected pod info
        self.cache_repo
            .update_device_listener_info(imei.to_string(), conf.common.pod_name.to_string())
            .await
            .unwrap_or_else(|e| {
                error!(
                    "Failed to update listener pod name for imei: {}. Error: {}",
                    imei, e
                )
            });
        Ok(DeviceAuthResponse {
            success: true,
            registered_device: Some(device),
            commands: commands,
            ..Default::default()
        })
    }
    async fn publish_device_data(&self, req: DeviceDataRequest) -> Result<()> {
        let Some(device) = req.clone().registered_device else {
            error!("RegisteredDevice isn't presents in the location data request");
            return Err(anyhow!(
                "RegisteredDevice is not presents in the location data request",
            ));
        };
        // publishing data to parse
        self.pubsub_repo.send_location_data(req).await?;

        // info!("[{}] Device data recieved : ", req.registered_device);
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
        info!("update_command request reached. {:?}", req.command);
        let maybe_cmd = req.command.clone();
        let Some(cmd) = maybe_cmd else {
            return Err(anyhow!("Command missed from update command request"));
        };
        // Publish command response to nats
        if let Err(e) = self.pubsub_repo.send_command_response(cmd.clone()).await {
            return Err(e);
        };
        // For now update the commands, TODO: Remove from cache after publishing to nats
        let _ = self.cache_repo.remove_device_command(cmd.imei).await;
        Ok(())
    }
}
