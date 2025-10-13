use anyhow::{Result, anyhow};

use crate::parsers::traits::Manager;
pub struct Parser;

const JIMIIOT_LOGIN_IDENTIFIER: u8 = 0;
const JIMIIOT_HEARTBEAT_IDENTIFIER: u8 = 0;
const JIMIIOT_LOCATION_DATA_IDENTIFIER: u8 = 0;
const JIMIIOT_LOCATION_CMD_RESPONSE_IDENTIFIER: u8 = 0;

impl Parser {
    pub fn new() -> Self {
        Parser
    }
}

impl Manager for Parser {
    fn get_device_id(&self, data: &[u8]) -> Result<String> {
        Ok("862476052991345".to_string()) // TODO: retrieve actual device id
    }
    fn check_crc(&self, data: &[u8]) -> Result<bool> {
        Ok(true) // TODO: check crc by comparing the data
    }
    fn get_data_type(&self, device_id: String, data: &[u8]) -> Result<String> {
        if data[3] == JIMIIOT_LOGIN_IDENTIFIER {
            Ok("HEARTBEAT".to_string())
        } else if data[3] == JIMIIOT_HEARTBEAT_IDENTIFIER {
            Ok("LOCATION_DATA".to_string())
        } else if data[3] == JIMIIOT_LOCATION_DATA_IDENTIFIER {
            Ok("LOGIN_DATA".to_string())
        } else if data[3] == JIMIIOT_LOCATION_CMD_RESPONSE_IDENTIFIER {
            Ok("COMMAND_RESPONSE".to_string())
        } else {
            Err(anyhow!("[{}] (JimiIOT) unknown data identifier", device_id))
        }
    }
}
