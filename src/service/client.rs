use std::sync::Arc;

use tokio::{net::tcp::OwnedWriteHalf, sync::Mutex};
use tracing::info;

use crate::{iot::common::v1::RegisteredDevice, parsers};

pub struct IotClient {
    pub device_id: String, // deviceid
    pub addr: String,      // Client's socket address
    // conn: TcpStream,
    pub writer: Arc<Mutex<OwnedWriteHalf>>, // Device Connection to write ack, commands back to device
    pub parser: Arc<Box<dyn parsers::Manager>>, // Parser details kept as part of the client to call parser specific implemented methods
    pub device: RegisteredDevice,               // Complete info about device
}

impl IotClient {
    pub fn info(&self) {}
}
