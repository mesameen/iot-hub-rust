use std::sync::Arc;

use tokio::{net::tcp::OwnedWriteHalf, sync::Mutex};

pub struct IotClient {
    pub device_id: String, // deviceid
    pub addr: String,      // Client's socket address
    // conn: TcpStream,
    pub writer: Arc<Mutex<OwnedWriteHalf>>,
}

impl IotClient {
    pub fn Info(&self) {
        println!()
    }
}
