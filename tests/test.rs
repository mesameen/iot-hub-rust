use std::{sync::Arc, time::Duration};

use anyhow::Result;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, tcp::OwnedWriteHalf},
    sync::Mutex,
    time::sleep,
};
use tracing::{error, info};

#[tokio::test]
async fn main() -> Result<(), String> {
    let _ = tracing_subscriber::fmt::try_init();
    let mut stream = match TcpStream::connect("localhost:8090").await {
        Ok(v) => {
            info!("sucessfully connected");
            v //return tcp stream
        }
        Err(e) => {
            return Err(format!("Failed to connect to server. Error: {}", e));
        }
    };
    println!("Connected to server at :8090");
    // Split the stream in to reader and writer
    let (mut reader, mut writer) = stream.into_split();
    let writer = Arc::new(Mutex::new(writer));
    let writer_clone = writer.clone();

    // Spawn background task to read data from the server
    tokio::spawn(async move {
        loop {
            let mut buf = vec![0u8; 4096];
            match reader.read(&mut buf).await {
                Ok(0) => {
                    info!("Server closed the connection")
                }
                Ok(n) => {
                    let data = &buf[..n];
                    info!("Recieved data: {}", hex::encode_upper(data));
                    if let Err(e) = handle_server_message(data, &writer_clone).await {
                        error!("Failed to respond to the server: {}", e);
                    }
                }
                Err(e) => {
                    error!("Failed to read from the server: {}", e);
                    break;
                }
            }
        }
    });
    let messages = vec![
        // login
        "787811010862476052991345803912C100023D2E0D0A",
        // command response
        "787811010868982050277151803619011020C8D70D0A",
        // heartbeat
        "78780A134004040001000FDC0EEE0D0A",
        // location (long one)
        "797901A938180104023732CB026C15D20C3989FA00D54400000381CC00000000247F000000000D63764CFF9E0001080868982050277151803619011020C8D70D0A",
    ];
    for msg in messages {
        info!("Sending: {}", msg);
        let payload = match get_hex(msg) {
            Ok(p) => p,
            Err(e) => {
                info!("Failed to decode hex message {}. Error: {}", msg, e);
                continue;
            }
        };
        if let Err(e) = writer.lock().await.write_all(&payload).await {
            info!("Failed to write data to tcp connection. Error: {}", e);
            break; // stop sending messages if connection is broken
        };
        info!("Sent: {:?}", msg);
        sleep(Duration::from_secs(5)).await;
    }
    info!("Finished sending messages. Waiting to test idle timeout...");
    sleep(Duration::from_secs(30)).await;

    info!("Client exiting.");
    Ok(())
}

fn get_hex(str: &str) -> Result<Vec<u8>, String> {
    hex::decode(str).map_err(|e| format!("Failed to decode hex string: {}", e))
}

async fn handle_server_message(data: &[u8], writer: &Arc<Mutex<OwnedWriteHalf>>) -> Result<()> {
    if data.starts_with(&[0x78, 0x78]) {
        match data.get(3) {
            Some(0x13) => {
                info!("Heartbeat recieved")
            }
            Some(0x01) => {
                info!("Login recieved")
            }
            Some(cmd) => {
                info!("")
            }
            None => println!("Invalid data from server"),
        }
    } else {
        info!("Unknown server data: {}", hex::encode_upper(data))
    }
    Ok(())
}
