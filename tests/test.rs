use std::time::Duration;

use tokio::{io::AsyncWriteExt, net::TcpStream, time::sleep};

#[tokio::test]
async fn main() -> Result<(), String> {
    let mut stream = match TcpStream::connect("localhost:8090").await {
        Ok(v) => {
            println!("sucessfully connected");
            v //return tcp stream
        }
        Err(e) => {
            return Err(format!("Failed to connect to server. Error: {}", e));
        }
    };
    println!("Connected to server at :8090");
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
        println!("Sending: {}", msg);
        let payload = match get_hex(msg) {
            Ok(p) => p,
            Err(e) => {
                println!("Failed to decode hex message {}. Error: {}", msg, e);
                continue;
            }
        };
        if let Err(e) = stream.write_all(&payload).await {
            println!("Failed to write data to tcp connection. Error: {}", e);
            break; // stop sending messages if connection is broken
        };
        println!("Sent: {:?}", msg);
        sleep(Duration::from_secs(5)).await;
    }
    println!("Finished sending messages. Waiting to test idle timeout...");
    sleep(Duration::from_secs(30)).await;

    println!("Client exiting.");
    Ok(())
}

fn get_hex(str: &str) -> Result<Vec<u8>, String> {
    hex::decode(str).map_err(|e| format!("Failed to decode hex string: {}", e))
}
