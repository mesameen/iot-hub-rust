use anyhow::{Result, anyhow};
use chrono::Utc;
use serde_json::json;
use tracing::{error, info};

use crate::{
    iot::common::v1::Command,
    model::{self, DeviceResponse, FromDeviceDataType},
    parsers::Repo,
};

#[derive(Clone)]
pub struct HowenParser {
    pub parser_info: model::ParserInfo,
    pub subscription_ct: String,
}

// login data
// Device Request: 	48 [01 01] 10 c8 00 00 00 7b 22 61 70 22
// Server Response:	40 01
const LOGIN_IDENTIFIER: &[u8; 4] = &[0x48, 0x01, 0x01, 0x10];

// Heartbeat event
// Device Request: 	48 01 01 00 00 00 00 00
// Server Response: 48 01 01 00 00 00 00 00
const HEARTBEAT_IDENTIFIER: &[u8; 8] = &[0x48, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00];

// Subscription response data
// Device sent: 48 01 [40 10] ....
const SERVICE_SUBSCRIPTION_RESP_IDENTIFIER: &[u8; 4] = &[0x48, 0x01, 0x40, 0x10];

// location / avl data
// Device Request: 48 01 [41 10] ...
// Server Response: 48 01 01 00 00 00 00 00
const LOCATION_IDENTIFIER: &[u8] = &[0x48, 0x01, 0x41, 0x10];

// alarm data
// Device Request: 48 01 [51 10] 86 01 ...
// Server Response: 48 01 51 40 00 00 00 00
const ALARM_IDENTIFIER: &[u8] = &[0x48, 0x01, 0x51, 0x10];

// file generation notification for the alarm
// Device Request: 48 01 [92 10] D8 00 ...
const FILE_GEN_NOTIF_IDENTIFIER: &[u8] = &[0x48, 0x01, 0x92, 0x10];

// MSG Types
const LOGIN_MSG_TYPE: u16 = 0x4001;
const SUBS_REQ_MSG_TYPE: u16 = 0x4040;

impl HowenParser {
    pub fn new() -> Self {
        Self {
            parser_info: model::ParserInfo {
                name: "HOWEN".to_string(),
                has_login_support: true,
                ..Default::default()
            },
            subscription_ct: "0x0375".to_string(), // chosen some services, calculate with test case test_describe_subscription
                                                   // subscription_ct: "0x0F".to_string(),
                                                   // subscription_ct: "943".to_string(),
                                                   //    subscription_ct: "0x3ff".to_string(),
        }
    }
    fn is_ack_required(&self, data_type: &model::FromDeviceDataType) -> bool {
        match data_type {
            FromDeviceDataType::Login
            | FromDeviceDataType::Heartbeat
            | FromDeviceDataType::AlarmData
            | FromDeviceDataType::LocationData => true,
            _ => false,
        }
    }
    // describe_subscription describes enabled subscriptions
    pub fn describe_subscription(ct: u16) {
        let names = [
            "location",
            "g_sensor",
            "basic_status",
            "comm_module",
            "fuel",
            "network",
            "wifi",
            "hdd",
            "alarm",
            "temp_humidity",
            "statistics",
            "button",
            "obd",
        ];
        println!("ct = 0x{:04X}", ct);
        for (i, name) in names.iter().enumerate() {
            println!(
                "{:15} bit{:02}: {:5} => {}",
                name,
                i,
                (ct >> i) & 1,
                if (ct >> i) & 1 == 1 { "ENABLED" } else { "-" }
            );
        }
    }
    fn get_subscriptions(&self, dn: String) -> Vec<Vec<u8>> {
        let mut subs = Vec::new();
        let ss = format!("status-{}-{:016X}", dn, Utc::now().timestamp_millis());

        let sub_req = model::SubscriptionRequest {
            ss,
            ct: self.subscription_ct.clone(),
        };
        // let res_bytes = serde_json::to_vec(&sub_req)?;
        match serde_json::to_vec(&sub_req) {
            Ok(sub_msg) => {
                let sub = self.frame_device_message(SUBS_REQ_MSG_TYPE, sub_msg);
                subs.push(sub);
            }
            Err(e) => {
                error!("Failed to serialize subscription JSON: {:?}", e)
            }
        };
        return subs;
    }
    // Note: Some times howen device is sending subscription response and location data in one packet
    // split_subscription_response helps to seperate both the data and verify subscription is successful or not
    fn split_subscription_response(&self, data: &[u8]) -> Result<(Vec<u8>, Vec<u8>)> {
        if let Some(pos) = data.windows(2).position(|w| w == [0x0A, 0x00]) {
            let end = pos + 2;
            let subscription_res = data[..end].to_vec();
            let subscription_data = data[end..].to_vec();
            Ok((subscription_res, subscription_data))
        } else {
            Err(anyhow!("Missing 0A00 delimeter in subscription response"))
        }
    }
    fn frame_device_message(&self, msg_type: u16, mut payload: Vec<u8>) -> Vec<u8> {
        // let mut payload = json.as_bytes().to_vec();
        // Append LF + NULL terminator as required by protocol
        payload.extend_from_slice(&[0x0A, 0x00]);
        let payload_length = payload.len() as u32;

        let mut data = Vec::with_capacity(8 + payload.len());
        // ID      - 1 byte  - 48
        // Version - 1 byte  - 01
        data.extend_from_slice(&[0x48, 0x01]);
        // Type    - 2 bytes - 01 40
        data.extend_from_slice(&msg_type.to_le_bytes());
        // Length  - 4 bytes - xx xx xx xx
        data.extend_from_slice(&payload_length.to_le_bytes());
        // Payload - x bytes
        data.extend_from_slice(&payload);
        data
    }
}

impl Repo for HowenParser {
    fn get_parser_info(&self) -> model::ParserInfo {
        return self.parser_info.clone();
    }
    fn get_imei(&self, data: &[u8]) -> Result<String> {
        // Check minimum at least 17 bytes from data
        if data.len() < 10 {
            return Err(anyhow!("Invalid data sent by howen device."));
        }
        let json_payload = &data[8..data.len() - 2];
        let val: model::SignalLinkRegistrationRequest = serde_json::from_slice(json_payload)?;
        Ok(val.imei)
    }
    fn get_data_type(&self, data: &[u8]) -> Result<model::FromDeviceDataType> {
        // min lenght 8, Hearbeat is just 8 bytes
        if data.len() < 8 {
            return Err(anyhow!("corrupted data"));
        }
        if data == HEARTBEAT_IDENTIFIER {
            Ok(FromDeviceDataType::Heartbeat)
        } else if data.starts_with(LOGIN_IDENTIFIER) {
            Ok(FromDeviceDataType::Login)
        } else if data.starts_with(SERVICE_SUBSCRIPTION_RESP_IDENTIFIER) {
            Ok(FromDeviceDataType::SubscriptionResponse)
        } else if data.starts_with(LOCATION_IDENTIFIER) {
            Ok(FromDeviceDataType::LocationData)
        } else if data.starts_with(ALARM_IDENTIFIER) {
            Ok(FromDeviceDataType::AlarmData)
        } else if data.starts_with(FILE_GEN_NOTIF_IDENTIFIER) {
            Ok(FromDeviceDataType::FileGenNotifData)
        } else {
            Err(anyhow!("unknown data sent"))
        }
    }
    fn get_device_response(
        &self,
        data_type: &model::FromDeviceDataType,
        data: &[u8],
    ) -> Result<DeviceResponse> {
        let mut response: Vec<u8> = Vec::new();
        // if ack isn't required return immediately
        if !self.is_ack_required(data_type) {
            return Err(anyhow!("acknowledgemnt isn't needed for {}", data_type));
        }
        match data_type {
            FromDeviceDataType::Login => {
                let json_payload = &data[8..data.len() - 2];
                let val: model::SignalLinkRegistrationRequest =
                    serde_json::from_slice(json_payload)?;
                info!(
                    "Data sent by device: {}",
                    serde_json::to_string_pretty(&val)?
                );
                let signal_res = model::SignalLinkRegistrationResponse {
                    err: "0".to_string(),
                    ss: val.ss,
                };
                let res_bytes = serde_json::to_vec(&signal_res)?;
                response = self.frame_device_message(LOGIN_MSG_TYPE, res_bytes);
                // Get subscriptions
                let subs = self.get_subscriptions(val.dn);
                return Ok(DeviceResponse {
                    data: response,
                    subscriptions: subs,
                    ..Default::default()
                });
            }
            FromDeviceDataType::Heartbeat => {
                // Same response for the heartbeat
                return Ok(DeviceResponse {
                    data: data.to_vec(),
                    ..Default::default()
                });
            }
            FromDeviceDataType::LocationData => {
                response.extend_from_slice(&[0x48, 0x01, 0x41, 0x40, 0x00, 0x00, 0x00, 0x00]);
                return Ok(DeviceResponse {
                    data: response,
                    ..Default::default()
                });
            }
            FromDeviceDataType::AlarmData => {
                response.extend_from_slice(&[0x48, 0x01, 0x51, 0x40, 0x00, 0x00, 0x00, 0x00]);
                return Ok(DeviceResponse {
                    data: response,
                    ..Default::default()
                });
            }
            FromDeviceDataType::SubscriptionResponse => {
                let (sub_res, _) = self.split_subscription_response(data)?;
                let sub_res_data = &sub_res[8..sub_res.len() - 2];
                let sub_res: model::SubscriptionResponse = serde_json::from_slice(&sub_res_data)?;
                info!(
                    "Subscription response sent by device: {}",
                    serde_json::to_string_pretty(&sub_res)?
                );
                return Ok(DeviceResponse {
                    data: response,
                    ..Default::default()
                });
            }
            FromDeviceDataType::FileGenNotifData => {
                return Ok(DeviceResponse {
                    data: response,
                    ..Default::default()
                });
            }
            _ => {
                return Err(anyhow!("unsupported acknowledgemnt"));
            }
        }
    }
    fn check_crc(&self, data: &[u8]) -> Result<bool> {
        Ok(true)
    }

    fn get_command(&self, command: Command) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }

    fn get_command_response(&self, data: &[u8]) -> Result<String> {
        // command response length is (11..15)
        let cmd_len = u32::from_be_bytes([data[11], data[12], data[13], data[14]]) as usize;
        let start = 15;
        let end = 15 + cmd_len;
        if end > data.len() {
            return Err(anyhow!("Response length out of range"));
        }
        let payload = String::from_utf8_lossy(&data[start..end]).to_string();
        Ok(payload)
    }
    // fn handle_subscription_response(&self, data: &[u8]) -> Result<()> {
    //     // let sub_res_data = &data[8..data.len() - 2];
    //     // let sub_res: model::SubscriptionResponse = serde_json::from_slice(&sub_res_data)?;
    //     let (sub_res, _) = self.split_subscription_response(data)?;
    //     let sub_res_data = &sub_res[8..sub_res.len() - 2];
    //     let sub_res: model::SubscriptionResponse = serde_json::from_slice(&sub_res_data)?;
    //     info!(
    //         "Subscription response sent by device: {}",
    //         serde_json::to_string_pretty(&sub_res)?
    //     );
    //     Ok(())
    // }
}

#[cfg(test)]
mod tests {
    use crate::{
        model::FromDeviceDataType,
        parsers::{HowenParser, Repo},
        util,
    };

    #[test]
    fn test_login_ack_response() {
        let parser = HowenParser::new();
        let signal_link_reg_login_data_req = "48010110c80000007b226170223a22222c226174223a2231222c22646e223a223238303831313032222c226474223a22307834303030222c22647475223a22323031382d30392d31322032303a31383a3134222c2267756964223a2236423842343536372d32334336333237422d41393938334336342d3733343833333636222c226d62223a223238303831313032222c227373223a2236423842343536372d32334336333237422d41393938334336342d3733343833333636222c22766572223a22563138303832394230227d0a00";
        let signal_link_reg_login_data_res = "48010140380000007B22657272223A2230222C227373223A2236423842343536372D32334336333237422D41393938334336342D3733343833333636227D0A00";
        let subscription_res = "48014040380000007b226374223a223635353335222c227373223a227374617475732d32383038313130322d30303030303145393642444642303130227d0a00";

        // decode the hex request
        let data = util::decode_hex_str(signal_link_reg_login_data_req)
            .expect("Failed to decode the login request from hex string");
        let data_type = parser
            .get_data_type(&data)
            .expect("Failed to get data type");
        assert_eq!(
            data_type,
            FromDeviceDataType::Login,
            "Login data type mismatch"
        );

        // Generate Ack response
        let res_data = parser
            .get_device_response(&data_type, &data)
            .expect("Failed to get the respose data from get_ack_response");

        // Encode ACK response back to hex
        let ack_res = util::encode_hex(&res_data.data);
        println!("ack_res : {}", ack_res);

        // Assert equality
        assert_eq!(
            ack_res, signal_link_reg_login_data_res,
            "ACK response mismatch"
        );

        let sub_res = util::encode_hex(&res_data.subscriptions[0]);
        println!("sub_res : {}", sub_res);

        // Assert equality
        // assert_eq!(
        //     ack_res, signal_link_reg_login_data_res,
        //     "ACK response mismatch"
        // );
    }

    #[test]
    fn test_data_type() {
        let parser = HowenParser::new();
        let subs_resp = "48014010380000007B22657272223A2230222C227373223A2236423842343536372D32334336333237422D41393938334336342D3733343833333636227D0A00";
        let data = util::decode_hex_str(subs_resp)
            .expect("Failed to decode the subs response data from hex string");
        let data_type = parser
            .get_data_type(&data)
            .expect("Failed to get data type");
        assert_eq!(
            data_type,
            FromDeviceDataType::SubscriptionResponse,
            "Subscription data type mismatch"
        );
    }

    #[test]
    fn test_heartbeat_ack_response() {
        let parser = HowenParser::new();
        let heartbeat_req_res = "4801010000000000";
        // decode the hex request
        let data = util::decode_hex_str(heartbeat_req_res)
            .expect("Failed to decode the heartbeat request from hex string");
        let data_type = parser
            .get_data_type(&data)
            .expect("Failed to get data type");
        assert_eq!(
            data_type,
            FromDeviceDataType::Heartbeat,
            "Heartbeat data type mismatch"
        );
        // Generate Ack response
        let res_data = parser
            .get_device_response(&data_type, &data)
            .expect("Failed to get the respose data from get_ack_response");

        // Encode ACK response back to hex
        let ack_res = util::encode_hex(&res_data.data);

        // Assert equality
        assert_eq!(ack_res, heartbeat_req_res, "ACK response mismatch");
    }

    #[test]
    fn test_location_ack_response() {
        let location_data = "4801411083000000217374617475732d32383038313130322d303030303031453936424446423031300012090e0b0320af03000112090e0b031a000800001815090071d88f080016472905000700000400000002000000810000001f00000103010f000000000000010001eaed0000000000000f00000000000000000000003f0000000000000000000000";
        let data = util::decode_hex_str(location_data)
            .expect("Failed to decode the location ack request from hex string");
        let parser = HowenParser::new();
        let data_type = parser
            .get_data_type(&data)
            .expect("Failed to get data type from request data.");
        assert_eq!(
            data_type,
            FromDeviceDataType::LocationData,
            "Location data type mismatch"
        );
    }

    #[test]
    fn test_get_command() {}

    #[test]
    fn test_describe_subscription() {
        HowenParser::describe_subscription(0x0375);
        HowenParser::describe_subscription(0x0F);
        HowenParser::describe_subscription(65535);
        HowenParser::describe_subscription(943);
    }
}
