use std::fmt::Debug;

use anyhow::{Result, anyhow};
use async_trait::async_trait;
use tokio::sync::mpsc;

use crate::{
    config, constants,
    iot::{common::v1::Command, data::v1::DeviceDataRequest},
    model,
    pubsub::nats,
};

#[async_trait]
pub trait PubSubRepo: Send + Sync + Debug {
    async fn send_location_data(&self, data: DeviceDataRequest) -> Result<()>;
    async fn send_command_response(&self, cmd: Command) -> Result<()>;
    async fn stream_commands(&self) -> Result<mpsc::Receiver<Command>>;
    async fn close(&mut self) -> Result<()>;
}

pub async fn new_pubsub_repo() -> Result<Box<dyn PubSubRepo>> {
    let conf = config::get_config();
    match conf.common.pubsub_name.as_str() {
        "nats" => Ok(Box::new(nats::Nats::new().await?)),
        other => Err(anyhow!("Unsupported pubsub configured. {}", other)),
    }
}
