use anyhow::{Result, anyhow};

use crate::{
    constants,
    parsers::{self, *},
};

const JIMIIOT_PROTOCOL_IDENTIFIER_PREFIXES: &[u8; 2] = &[0x78, 0x78];

pub trait Manager: Sync + Send {
    // get_device_id returns deviceid string and erroor
    fn get_device_id(&self, data: &[u8]) -> Result<String>;
    // check_crc checks the data recieved over tcp is correct or not by comparing CRC
    fn check_crc(&self, data: &[u8]) -> Result<bool>;
    // get_data_type identifies the data type sent by device
    fn get_data_type(&self, device_id: String, data: &[u8]) -> Result<constants::DeviceDataType>;
}

// get_parser_type returns the parser implementation
pub fn get_parser_type(data: &[u8]) -> Result<Box<dyn Manager>> {
    // Jimi IOT Parser
    if data.starts_with(JIMIIOT_PROTOCOL_IDENTIFIER_PREFIXES) {
        return Ok(Box::new(JimiIOTParser::new()));
    }
    Err(anyhow!("unsupported parser"))
}
