use std::sync::{
    Arc,
    atomic::{AtomicI32, Ordering},
};

use anyhow::Result;
use chrono::{DateTime, TimeZone, Utc};
use tokio::{
    io::AsyncWriteExt,
    net::tcp::OwnedWriteHalf,
    sync::{
        Mutex,
        mpsc::{self, Receiver},
        oneshot,
    },
    time::Instant,
};
use tracing::{debug, error, info};

use crate::{
    constants,
    iot::{
        command::v1::UpdateCommandRequest, common::v1::RegisteredDevice,
        data::v1::DeviceDataRequest,
    },
    iothubservice::IotHubServiceRepo,
    model::{CommandInfo, FromDeviceDataType, ToDeviceDataType},
    parsers, util,
};

pub struct IotClient {
    pub imei: String,                        // imei
    pub addr: String,                        // Client's socket address
    pub writer: Arc<Mutex<OwnedWriteHalf>>, // Device Connection to write ack, commands back to device
    pub parser: Arc<Box<dyn parsers::Repo>>, // Parser details kept as part of the client to call parser specific implemented methods
    pub device: RegisteredDevice,            // Complete info about device

    // commands
    // commands queue
    command_tx: Mutex<Option<mpsc::Sender<CommandInfo>>>,
    // wait for command response
    command_response_tx: Arc<Mutex<Option<oneshot::Sender<()>>>>,
    // track last command sent
    current_command: Arc<Mutex<Option<CommandInfo>>>, // Currently sent command to device

    pub iot_hub_service: Arc<Box<dyn IotHubServiceRepo>>,
    // connected_at tells us at at what time it connected, later can calculate the connected time
    pub connected_at: i64,
    // tracks how many messages sent by device to server
    pub sent: AtomicI32,
    // tracks how many messages recieved by device from server
    pub recv: AtomicI32,
}

impl IotClient {
    pub fn new(
        imei: String,
        addr: String,
        writer: Arc<Mutex<OwnedWriteHalf>>,
        parser: Arc<Box<dyn parsers::Repo>>,
        device: RegisteredDevice,
        iot_hub_service: Arc<Box<dyn IotHubServiceRepo>>,
    ) -> Arc<Self> {
        let (cmd_tx, cmd_rx) = mpsc::channel::<CommandInfo>(100);
        let client = Arc::new(Self {
            imei,
            addr,
            writer,
            parser,
            device,
            command_tx: Mutex::new(Some(cmd_tx)),
            command_response_tx: Arc::new(Mutex::new(None)),
            current_command: Arc::new(Mutex::new(None)),
            iot_hub_service,
            connected_at: Utc::now().timestamp_millis(),
            sent: AtomicI32::new(1), // because cleint connects with first message
            recv: AtomicI32::new(0),
        });
        let client_clone = client.clone();
        // Call this Only for actual device with imei
        if !client.imei.is_empty() {
            // Background task to handle sequential commands
            tokio::spawn(async move {
                client_clone.handle_commands(cmd_rx).await;
                // while let Some(cmd) = cmd_rec.recv().await {
                //     // sending command to device
                //     if let Err(e) = client_clone.send_to_device(&cmd.data).await {
                //         client_clone.error(format!(
                //             "failed to send command:{}. Error: {}",
                //             cmd.command.data, e
                //         ));
                //         continue;
                //     };
                //     // wait for response if required
                //     if cmd.command.is_response_required {
                //         // Store waiter until response recieved
                //         let (tx, rx) = oneshot::channel();
                //         *client_clone.command_response_sender.lock().await = Some(tx);
                //         let _ = rx.await;
                //     }
                // }
            });
        }
        client
    }
    // handle_commands sends commands to device one after another by waiting to get the response to previously sent message
    pub async fn handle_commands1(&self, mut cmd_rec: Receiver<CommandInfo>) {
        while let Some(mut cmd) = cmd_rec.recv().await {
            // sending command to device
            if let Err(e) = self
                .send_to_device(ToDeviceDataType::Command, &cmd.data)
                .await
            {
                self.error(format!(
                    "failed to send command:{}. Error: {}",
                    cmd.command.data, e
                ));
                continue;
            };
            // updating the device recieving messages count
            self.incr_recv();
            // wait for response if required
            if cmd.command.is_response_required {
                cmd.sent_at = Some(Instant::now());
                *self.current_command.lock().await = Some(cmd.clone());

                // Store waiter until response recieved
                let (tx, rx) = oneshot::channel();
                *self.command_response_tx.lock().await = Some(tx);

                // Waiting for the response
                if rx.await.is_err() {
                    self.error(format!(
                        "Timeout or disconnect while waiting for the repsonse to {}",
                        cmd.command.data
                    ));
                }
                // After wait is over remove the current command because, no command sent to device right now
                *self.current_command.lock().await = None;
            }
        }
    }
    // handle_commands sends commands to device one after another by waiting to get the response to previously sent message
    pub async fn handle_commands(&self, mut cmd_rec: Receiver<CommandInfo>) {
        while let Some(mut cmd) = cmd_rec.recv().await {
            // handle expiry
            if Utc::now().timestamp_millis() > cmd.command.expires_at_ms {
                self.error(format!(
                    "Command {} expired at {:?} before sending",
                    cmd.command.data,
                    Utc.timestamp_millis_opt(cmd.command.expires_at_ms)
                ));
                continue;
            }
            let mut attempt: i32 = 0;
            let mut send_success = false;
            // retrying in case if there is a failure
            while attempt < cmd.command.max_retries {
                attempt += 1;
                cmd.command.retries_count = attempt;

                match self
                    .send_to_device(ToDeviceDataType::Command, &cmd.data)
                    .await
                {
                    Ok(_) => {
                        send_success = true;
                        break; // success -> stop trying
                    }
                    Err(e) => {
                        self.error(format!(
                            "Failed to send command {} attempt {}/{}. Error: {}",
                            cmd.command.data, attempt, cmd.command.max_retries, e
                        ));
                    }
                }
            }
            if !send_success {
                self.error(format!(
                    "Giving up on command {} after {} failed send attempts",
                    cmd.command.data, cmd.command.max_retries
                ));
            }

            // updating the device recieving messages count
            self.incr_recv();
            // continue for the rest of commands if wait isn't required
            if !cmd.command.is_response_required {
                continue;
            }

            // ONE time response wait
            cmd.sent_at = Some(Instant::now());
            cmd.command.sent_to_device = true;
            cmd.command.sent_at_ms = Utc::now().timestamp_millis();
            *self.current_command.lock().await = Some(cmd.clone());

            // Store waiter until response recieved
            let (tx, rx) = oneshot::channel();
            *self.command_response_tx.lock().await = Some(tx);

            if rx.await.is_err() {
                self.error(format!(
                    "Timeout or disconnect while waiting for the repsonse to {}",
                    cmd.command.data
                ));
            }
            // After wait is over remove the current command because, no command sent to device right now
            *self.current_command.lock().await = None;
        }
    }
    // enque command (either await or fire-or-forget)
    pub async fn enqueue_command(self: &Arc<Self>, cmd: CommandInfo) {
        self.info(format!(
            "Enqueuing command: {} for sending to device.",
            cmd.command.data
        ));
        if let Some(tx) = self.command_tx.lock().await.as_ref() {
            if let Err(_) = tx.send(cmd.clone()).await {
                self.error(format!("Failed to enqueue command {}", cmd.command.data));
                return;
            }
        } else {
            self.error(format!("Command send channel closed"));
        }
    }
    // // close_commands_waiter closes the command response sender
    // pub async fn close_commands_waiter(&self) {
    //     info!("close_commands_waiter called");
    //     self.command_sender.closed();
    //     if let Some(waiter) = self.command_response_sender.lock().await.take() {
    //         info!("close_commands_waiter waiter closed");
    //         let _ = waiter.send(());
    //     }
    // }
    // called when command response recieved from device
    pub async fn on_command_response(&self) {
        if let Some(tx) = self.command_response_tx.lock().await.take() {
            let _ = tx.send(());
        }
    }
    pub fn info(&self, message: String) {
        info!(
            "[{}] ({}) {}",
            self.imei,
            self.parser.get_parser_info().name,
            message
        );
    }
    pub fn debug(&self, message: String) {
        debug!(
            "[{}] ({}) {}",
            self.imei,
            self.parser.get_parser_info().name,
            message
        );
    }
    pub fn error(&self, message: String) {
        error!(
            "[{}] ({}) {}",
            self.imei,
            self.parser.get_parser_info().name,
            message
        );
    }
    pub async fn send_to_device(&self, data_type: ToDeviceDataType, data: &[u8]) -> Result<()> {
        // Lock the writer
        let mut writer = self.writer.lock().await;
        // write all bytes
        writer.write_all(data).await?;
        writer.flush().await?;
        info!(
            "[{}] ({}) ({}) {} {}",
            self.imei,
            self.parser.get_parser_info().name,
            data_type,
            constants::DATA_SENT_ARROW,
            util::encode_hex(data)
        );
        Ok(())
    }
    // get_current_command returns the current command send to device
    pub async fn get_current_command(&self) -> Option<CommandInfo> {
        // let cur_command = self.current_command.lock().await.clone();
        // Ok(cur_command)
        self.current_command.lock().await.clone()
    }
    pub async fn cleanup(&self) {
        self.info(format!("cleaning up the client before dropping"));
        // Drop command sender to close the channel
        if let Some(tx) = self.command_tx.lock().await.take() {
            drop(tx);
        }
        // notify any awaiting command
        if let Some(tx) = self.command_response_tx.lock().await.take() {
            let _ = tx.send(());
        }
    }
    pub async fn process_device_data(&self, data: &[u8]) -> Result<()> {
        // updating device messages sent count
        self.incr_sent();
        // self.debug(format!(
        //     "{} {}",
        //     constants::DATA_RECIEVED_ARROW,
        //     util::encode_hex(data)
        // ));
        // Check the CRC whether expected the data is recieved or not if not publish it to Corrupted data
        match self.parser.check_crc(data) {
            Ok(true) => {
                // client.info(format!("recieved correct data verified with CRC"));
            }
            Ok(false) => {
                self.error(format!("recieved corrupted data. invalid checksum"));
                // TODO - need to send the corrupted data to iot-hub-service
                return Ok(());
            }
            Err(e) => {
                self.error(format!("failed to check CRC. Error: {}", e));
                return Ok(());
            }
        }
        // once CRC check fine, proceeding to handle the data
        let data_type = match self.parser.get_data_type(data) {
            Ok(data_type) => data_type,
            Err(_) => {
                // error!("[{}] sent un supported data type. Data: {:0X?}", imei, data);
                self.error(format!(
                    "sent un supported data type. Data: {:0X?}",
                    util::encode_hex(data)
                ));
                return Ok(());
            }
        };
        self.info(format!(
            "({}) {} {}",
            data_type,
            constants::DATA_RECIEVED_ARROW,
            util::encode_hex(data)
        ));

        // handle based on the data_type
        match data_type {
            // this case data has to be sent for parsing and some devices expects ACK need to handle
            FromDeviceDataType::LocationData => {
                // match self.iot_hub_service.publish_device_data(DeviceDataRequest{
                match self
                    .iot_hub_service
                    .publish_device_data(DeviceDataRequest {
                        registered_device: Some(self.device.clone()),
                        data: data.to_vec(),
                        listener_datetime_ms: Utc::now().timestamp_millis(),
                        ..Default::default()
                    })
                    .await
                {
                    Ok(_) => {
                        self.debug("location data published to iot-hub-service".to_string());
                    }
                    Err(e) => {
                        self.error(format!(
                            "failed to publish location data to iot-hub-service. Error: {}",
                            e
                        ));
                        return Ok(());
                    }
                };
                // After publishing succesfully send ack if required so that we're confirming the device we've recieved the data
                if let Ok(ack) = self
                    .parser
                    .get_device_response(&FromDeviceDataType::LocationData, data)
                {
                    // sending ack to device
                    self.send_to_device(ToDeviceDataType::LocationDataAck, &ack.data)
                        .await
                        .unwrap_or_else(|e| {
                            self.error(format!("failed to send ACK. Error: {}", e));
                        });
                }
            }
            FromDeviceDataType::SubscriptionResponse => {
                // if let Err(e) = self.parser.handle_subscription_response(data) {
                //     self.error(format!(
                //         "failed to handle subscription response {}. Error: {}",
                //         util::encode_hex(data),
                //         e
                //     ));
                // }
                // nothing to do with subscription response for now
                let _ = self
                    .parser
                    .get_device_response(&FromDeviceDataType::Heartbeat, data);
            }
            // this case parse the command response data and publish it for further processing
            FromDeviceDataType::CommandResponse => {
                match self.parser.get_command_response(data) {
                    Ok(msg) => {
                        // TODO: publish the command response to iot-hub-service along with entire command
                        if let Some(current_command) = self.get_current_command().await {
                            if let Some(cmd_ellapsed_time) = current_command.sent_at {
                                self.info(format!("Command response from device: {}. Time took for response: {:?}", msg, cmd_ellapsed_time.elapsed()));
                            } else {
                                self.info(format!("Command response from device: {}", msg));
                            }
                            let mut cmd = current_command.clone();
                            cmd.command.response = msg;
                            // Update the command response to iot-hub-service
                            // match self.iot_hub_service.update_command(UpdateCommandRequest{
                            match self
                                .iot_hub_service
                                .update_command(UpdateCommandRequest {
                                    command: Some(cmd.command),
                                    ..Default::default()
                                })
                                .await
                            {
                                Ok(_) => self.info("updated the command response".to_string()),
                                Err(e) => self.error(format!(
                                    "Failed to update command reponse. Error: {}",
                                    e
                                )),
                            }
                        };
                        // updating recieved the response to allow to send further command
                        self.on_command_response().await;
                    }
                    Err(e) => {
                        self.error(format!(
                            "failed to get command response from data. Error: {}",
                            e
                        ));
                    }
                }
            }
            FromDeviceDataType::Heartbeat => {
                if let Ok(ack) = self
                    .parser
                    .get_device_response(&FromDeviceDataType::Heartbeat, data)
                {
                    // sending ack to device
                    self.send_to_device(ToDeviceDataType::HeartbeatAck, &ack.data)
                        .await
                        .unwrap_or_else(|e| {
                            // error!("[{}] failed to send ACK. Error: {}", imei, e);
                            self.error(format!("failed to send ACK. Error: {}", e));
                        });
                }
            }
            FromDeviceDataType::Login => {
                if let Ok(ack) = self
                    .parser
                    .get_device_response(&FromDeviceDataType::Login, data)
                {
                    // sending ack to device
                    self.send_to_device(ToDeviceDataType::LoginAck, &ack.data)
                        .await
                        .unwrap_or_else(|e| {
                            self.error(format!("failed to send ACK. Error: {}", e));
                            // error!("[{}] failed to send ACK. Error: {}", imei, e);
                        });
                }
            }
            FromDeviceDataType::AlarmData => {
                if let Ok(ack) = self
                    .parser
                    .get_device_response(&FromDeviceDataType::AlarmData, data)
                {
                    // sending ack to device
                    self.send_to_device(ToDeviceDataType::AlarmAck, &ack.data)
                        .await
                        .unwrap_or_else(|e| {
                            self.error(format!("failed to send ACK. Error: {}", e));
                        });
                }
            }
            FromDeviceDataType::FileGenNotifData => {
                self.parser
                    .get_device_response(&FromDeviceDataType::FileGenNotifData, data);
            }
        }
        Ok(())
    }
    pub fn incr_sent(&self) {
        self.sent.fetch_add(1, Ordering::Relaxed);
    }
    pub fn incr_recv(&self) {
        self.recv.fetch_add(1, Ordering::Relaxed);
    }
}
