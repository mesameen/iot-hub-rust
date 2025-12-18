use crate::{
    config, constants,
    iot::{common::v1::Command, data::v1::DeviceDataRequest},
    pubsub::PubSubRepo,
};
use anyhow::{Result, anyhow};
use async_nats::jetstream::{self, Context};
use async_nats::{Client, ConnectOptions, client::traits::Subscriber};
use async_trait::async_trait;
use crc32fast::Hasher;
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::sync::{RwLock, mpsc};
use tokio_stream::StreamExt;
use tracing::{error, info};

#[derive(Debug)]
pub struct Nats {
    client: Client,
    stream: Context,
    partition_cache: Arc<RwLock<HashMap<String, u32>>>, // calculate imei cache and lookup later
}

impl Nats {
    pub async fn new() -> Result<Self> {
        let conf = config::get_config();
        let cluster_urls: Vec<&str> = conf.nats.address.split(',').map(str::trim).collect();
        let nc = ConnectOptions::new()
            .name(&conf.common.app_name)
            .reconnect_delay_callback(|attemps| {
                let max_delay_in_sec = 30;
                let delay_in_sec = 2u64.pow(attemps.min(5) as u32);
                let delay = Duration::from_secs(delay_in_sec.min(max_delay_in_sec));
                tracing::info!(
                    "Reconnect NATS attempt {}, retrying in {:?}",
                    attemps,
                    delay
                );
                delay
            })
            .nkey(conf.nats.auth.clone())
            .connect(cluster_urls)
            .await?;
        // Create a stream
        let js = async_nats::jetstream::new(nc.clone());
        tracing::info!("Connected to NATS successfully");
        Ok(Self {
            client: nc,
            stream: js,
            partition_cache: Arc::new(RwLock::new(HashMap::new())),
        })
    }
    async fn get_partition(&self, imei: String) -> u32 {
        let conf = config::get_config();
        // Try to get from cache first
        if let Some(&partition) = self.partition_cache.read().await.get(&imei) {
            return partition;
        };

        // calculate and cache
        let mut hasher = Hasher::new();
        hasher.update(imei.as_bytes());
        let hash = hasher.finalize();
        let partition = hash % conf.nats.no_of_partions as u32;
        // updating the cache
        self.partition_cache.write().await.insert(imei, partition);
        return partition;
    }
}

#[async_trait]
impl PubSubRepo for Nats {
    async fn stream_commands(&self) -> Result<mpsc::Receiver<Command>> {
        let conf = config::get_config();
        let (tx, rx) = mpsc::channel(100);
        let sub = conf
            .nats
            .commands_subject
            .replace("{pod}", &conf.common.pod_name);
        let mut stream = self.client.subscribe(sub.clone()).await?;
        info!(
            "Subscribed to NATS subject: {} to recieve the commands",
            sub.clone()
        );
        // spawing task to recieve the commands from nats asynchronously
        tokio::spawn(async move {
            while let Some(msg) = stream.next().await {
                match serde_json::from_slice::<Command>(&msg.payload) {
                    Ok(cmd) => {
                        if let Err(e) = tx.send(cmd).await {
                            error!(
                                "Failed to send recieved commands from nats to process it further. Error: {}",
                                e
                            );
                            continue;
                        };
                    }
                    Err(e) => {
                        error!(
                            "Failed to unmarshal the command payload from NATS. Error: {}",
                            e
                        );
                        continue;
                    }
                }
            }
        });
        Ok(rx)
    }
    async fn send_location_data(&self, data: DeviceDataRequest) -> Result<()> {
        let conf = config::get_config();
        // converting in to json before publishing
        // [IMPR]: publish it as proto to reduce the payload
        let payload = match serde_json::to_vec(&data) {
            Ok(data) => data,
            Err(e) => {
                error!(
                    "Failed to create json from Device Data for publishing to parse: {}",
                    e
                );
                return Err(e.into());
            }
        };
        let device = data
            .registered_device
            .ok_or_else(|| anyhow!("Registered device isn't presents to send data for parsing"))?;
        info!(
            "Location data publishing to NATS : {}",
            String::from_utf8_lossy(&payload)
        );
        // Determine partition
        // let mut hasher = Hasher::new();
        // hasher.update(device.imei.as_bytes());
        // let hash = hasher.finalize();
        // let partition = hash % conf.nats.no_of_partions as u32;
        let partition = self.get_partition(device.imei.clone()).await;

        // publishing to device specific stream to maintain the order
        let sub_name = conf
            .nats
            .location_raw_subject
            .replace(constants::PARTITION_PLACEHOLDER, &partition.to_string());
        match self.stream.publish(sub_name.clone(), payload.into()).await {
            Ok(_) => {
                info!("[{}] location data published to {}", device.imei, &sub_name)
            }
            Err(e) => {
                error!(
                    "[{}] lcation data failed to publish to {}. Error: {:?}",
                    device.imei, &sub_name, e
                );
                return Err(anyhow!(
                    "[{}] lcation data failed to publish to {}",
                    device.imei,
                    &sub_name
                ));
            }
        }
        if let Err(e) = self.client.flush().await {
            tracing::error!("Failed to flush message: {:?}", e);
        }
        Ok(())
    }
    async fn send_command_response(&self, cmd: Command) -> Result<()> {
        let payload = match serde_json::to_vec(&cmd) {
            Ok(data) => data,
            Err(e) => {
                error!(
                    "Failed to marshal the command response to send to nats. Error: {}",
                    e
                );
                return Err(e.into());
            }
        };
        let conf = config::get_config();
        let sub_name = conf
            .nats
            .commands_response_subject
            .replace("{imei}", &cmd.imei);
        // publishing to nats
        match self.stream.publish(sub_name.clone(), payload.into()).await {
            Ok(_) => {
                info!("[{}] command reponse published to {}", cmd.imei, sub_name);
            }
            Err(e) => {
                error!(
                    "Failed to publish the command response to nats. Error: {}",
                    e
                );
                return Err(e.into());
            }
        };
        if let Err(e) = self.client.flush().await {
            error!("Failed to flush command response message. Error: {}", e);
            return Err(e.into());
        }
        Ok(())
    }
    async fn close(&mut self) -> anyhow::Result<()> {
        Ok(())
    }
}
