use anyhow::{Result, anyhow};

use crate::{
    iot::common::v1::Command,
    model::{self, DeviceResponse, FromDeviceDataType},
    parsers::Repo,
};

#[derive(Clone)]
pub struct JimiIOTParser {
    pub parser_info: model::ParserInfo,
}

// ProtocolNumbers (4th) defines type of the event
// login event
// Device Request: 	78 78 11 [01] 07 52 53 36 78 90 02 42 70 00 32 01 00 05 12 79 0D 0A
// Server Response:	78 78 05 [01] 00 05 9F F8 0D 0A
const JIMIIOT_LOGIN_IDENTIFIER: u8 = 0x01;
// Heartbeat event
// Device Request: 	78 78 0A [13] 40 04 04 00 01 00 0F DC EE 0D 0A
// Server Response: 78 78 05 [13] 01 00 E1 A0 0D 0A
const JIMIIOT_HEARTBEAT_IDENTIFIER: u8 = 0x13;
// Location packet
// Device Request: 79 79 01 [A9] 38 18 01 04 02 37 32 CB 02 6C 15 .....
// Server Response: NA
const JIMIIOT_LOCATION_DATA_IDENTIFIER: u8 = 0xA9;
// Command sent by server to the device
// Server Sent :   78 78 20 [80] 18 00 00 00 00 53 4f 53 2c ...
// Device Respond: 79 79 00 9D [21] 00 00 00 00 01 42 ...
const JIMIIOT_CMD_RESPONSE_IDENTIFIER: u8 = 0x80;

impl JimiIOTParser {
    pub fn new() -> Self {
        Self {
            parser_info: model::ParserInfo {
                name: "JIMI IOT".to_string(),
                has_login_support: true,
                ..Default::default()
            },
        }
    }
    fn is_ack_required(&self, data_type: &model::FromDeviceDataType) -> bool {
        match data_type {
            FromDeviceDataType::Login | FromDeviceDataType::Heartbeat => true,
            _ => false,
        }
    }
}

impl Repo for JimiIOTParser {
    fn get_parser_info(&self) -> model::ParserInfo {
        return self.parser_info.clone();
    }
    fn get_imei(&self, data: &[u8]) -> Result<String> {
        Ok("862476052991345".to_string()) // TODO: retrieve actual device id
    }
    fn check_crc(&self, data: &[u8]) -> Result<bool> {
        Ok(true) // TODO: check crc by comparing the data
    }
    fn get_data_type(&self, data: &[u8]) -> Result<model::FromDeviceDataType> {
        match data[3] {
            JIMIIOT_LOGIN_IDENTIFIER => Ok(FromDeviceDataType::Login),
            JIMIIOT_HEARTBEAT_IDENTIFIER => Ok(FromDeviceDataType::Heartbeat),
            JIMIIOT_LOCATION_DATA_IDENTIFIER => Ok(FromDeviceDataType::LocationData),
            JIMIIOT_CMD_RESPONSE_IDENTIFIER => Ok(FromDeviceDataType::CommandResponse),
            _ => Err(anyhow!("unknown data sent")),
        }
    }
    fn get_device_response(
        &self,
        data_type: &model::FromDeviceDataType,
        input_data: &[u8],
    ) -> Result<DeviceResponse> {
        let response: Vec<u8> = Vec::new();
        // if ack isn't required return immediately
        if !self.is_ack_required(data_type) {
            return Err(anyhow!("unsupported acknowledgemnt"));
        }
        match data_type {
            FromDeviceDataType::Login => {
                return Ok(DeviceResponse {
                    data: response,
                    ..Default::default()
                });
            }
            FromDeviceDataType::Heartbeat => {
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
    fn get_command(&self, command: Command) -> Result<Vec<u8>> {
        Ok(Vec::new())
    }
    fn get_command_response(&self, data: &[u8]) -> Result<String> {
        Ok("".to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::model::FromDeviceDataType;
    use crate::parsers::{JimiIOTParser, Repo};

    #[test]
    fn test_parser_name() {
        let p = JimiIOTParser::new();
        assert_eq!(p.get_parser_info().name, "JIMI IOT");
    }

    #[test]
    fn test_get_data_type_variants() {
        let p = JimiIOTParser::new();
        // login
        let mut data = vec![0u8; 5];
        data[3] = super::JIMIIOT_LOGIN_IDENTIFIER;
        assert!(matches!(
            p.get_data_type(&data).unwrap(),
            FromDeviceDataType::Login
        ));

        data[3] = super::JIMIIOT_HEARTBEAT_IDENTIFIER;
        assert!(matches!(
            p.get_data_type(&data).unwrap(),
            FromDeviceDataType::Heartbeat
        ));

        data[3] = super::JIMIIOT_LOCATION_DATA_IDENTIFIER;
        assert!(matches!(
            p.get_data_type(&data).unwrap(),
            FromDeviceDataType::LocationData
        ));

        data[3] = super::JIMIIOT_CMD_RESPONSE_IDENTIFIER;
        assert!(matches!(
            p.get_data_type(&data).unwrap(),
            FromDeviceDataType::CommandResponse
        ));
    }

    #[test]
    fn test_is_ack_required_and_ack_response() {
        let p = JimiIOTParser::new();
        assert!(p.is_ack_required(&FromDeviceDataType::Login));
        assert!(p.is_ack_required(&FromDeviceDataType::Heartbeat));
        assert!(!p.is_ack_required(&FromDeviceDataType::LocationData));

        // get_ack_response returns Ok(vec) (currently empty vec) for Login/Heartbeat
        let data = vec![0u8; 10];
        let ack = p
            .get_device_response(&FromDeviceDataType::Login, &data)
            .unwrap();
        assert!(ack.data.is_empty());

        let ack = p
            .get_device_response(&FromDeviceDataType::Heartbeat, &data)
            .unwrap();
        assert!(ack.data.is_empty());
    }

    #[test]
    fn test_get_imei_and_crc() {
        let p = JimiIOTParser::new();
        let data = vec![0u8; 20];
        // get_imei currently returns fixed imei
        let imei = p.get_imei(&data).unwrap();
        assert_eq!(imei, "862476052991345");

        // check_crc currently returns Ok(true)
        assert!(p.check_crc(&data).unwrap());
    }
}
