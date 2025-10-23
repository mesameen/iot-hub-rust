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
    let mut stream = match TcpStream::connect("localhost:8080").await {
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
    let messages = get_teltonika_msgs();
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
    sleep(Duration::from_secs(40)).await;

    info!("Client exiting.");
    Ok(())
}

fn get_hex(str: &str) -> Result<Vec<u8>, String> {
    hex::decode(str).map_err(|e| format!("Failed to decode hex string: {}", e))
}

fn get_jimi_msgs() -> Vec<&'static str> {
    let msgs = vec![
        // login
        "787811010862476052991345803912C100023D2E0D0A",
        // command response
        "787811010868982050277151803619011020C8D70D0A",
        // heartbeat
        "78780A134004040001000FDC0EEE0D0A",
        // location (long one)
        "797901A938180104023732CB026C15D20C3989FA00D54400000381CC00000000247F000000000D63764CFF9E0001080868982050277151803619011020C8D70D0A",
    ];
    return msgs;
}

fn get_teltonika_msgs() -> Vec<&'static str> {
    let msgs = vec![
        // login
        "000F383636393037303533333733343639",
        // location (long one)
        "000000000000023D8E060000019A0A5073A002000000000000000000000000000000004E000D000500EF0100F00000150500C800004502000500B5000000B6000000424B300043000000440000000200F10000A5A200100118C6E80001004E000000000000000000000000019A0A57805002000000000000000000000000000000004E000D000500EF0100F00000150500C800004502000500B5000000B6000000424B2B0043000000440000000200F10000A5A200100118C6E80001004E000000000000000000000000019A0B5CDA9002000000000000000000000000000000004E000D000500EF0100F00000150500C800004502000500B5000000B6000000424B180043000000440000000200F10000A5A200100118C6E80001004E000000000000000000000000019A0B5CFDB802000000000000000000000000000000004E000D000500EF0100F00000150500C800004502000500B5000000B6000000424B160043000000440000000200F10000A5A200100118C6E80001004E000000000000000000000000019A0B6035F002000000000000000000000000000000004E000D000500EF0100F00000150500C800004502000500B5000000B6000000424B0B0043000000440000000200F10000A5A200100118C6E80001004E000000000000000000000000019A0BB0D2A802000000000000000000000000000000004E000D000500EF0100F00000150500C800004502000500B5000000B6000000424B1F0043000000440000000200F10000A5A200100118C6E80001004E0000000000000000000006000037FD",
    ];
    return msgs;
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
