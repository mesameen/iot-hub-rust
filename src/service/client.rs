use std::sync::Arc;

use anyhow::Result;
use tokio::{io::AsyncWriteExt, net::tcp::OwnedWriteHalf, sync::Mutex};
use tracing::info;

use crate::{constants, iot::common::v1::RegisteredDevice, parsers, util};

pub struct IotClient {
    pub device_id: String,                   // deviceid
    pub addr: String,                        // Client's socket address
    pub writer: Arc<Mutex<OwnedWriteHalf>>, // Device Connection to write ack, commands back to device
    pub parser: Arc<Box<dyn parsers::Repo>>, // Parser details kept as part of the client to call parser specific implemented methods
    pub device: RegisteredDevice,            // Complete info about device
}

impl IotClient {
    pub async fn send_to_device(&self, data: &[u8]) -> Result<()> {
        // Lock the writer
        let mut writer = self.writer.lock().await;
        // write all bytes
        writer.write_all(data).await?;
        writer.flush().await?;
        info!(
            "[{}] {} {}",
            self.device_id,
            constants::DATA_SENT_ARROW,
            util::encode_hex(data)
        );
        Ok(())
    }
}
