use anyhow::{Result, anyhow};

use crate::{
    constants, model,
    parsers::{self, *},
};

const JIMIIOT_PROTOCOL_IDENTIFIER_PREFIXES: &[u8; 2] = &[0x78, 0x78];

pub trait Repo: Sync + Send {
    // get_device_id returns deviceid string and error
    fn get_device_id(&self, data: &[u8]) -> Result<String>;
    // check_crc checks the data recieved over tcp is correct or not by comparing CRC
    fn check_crc(&self, data: &[u8]) -> Result<bool>;
    // get_data_type identifies the data type sent by device
    fn get_data_type(&self, data: &[u8]) -> Result<model::DeviceDataType>;
    // is_ack_required expects the data type and can configure whether it supports ack or not
    fn is_ack_required(&self, data_type: &model::DeviceDataType) -> bool;
    // get_response returns the data which either data publishing it to parse or data supposed to send back to device like ack
    fn get_ack_response(&self, data_type: &model::DeviceDataType, data: &[u8]) -> Result<Vec<u8>>;
}

// get_parser_type returns the parser implementation
pub fn get_parser_type(data: &[u8]) -> Result<Box<dyn Repo>> {
    // Jimi IOT Parser
    if data.starts_with(JIMIIOT_PROTOCOL_IDENTIFIER_PREFIXES) {
        return Ok(Box::new(JimiIOTParser::new()));
    }
    Err(anyhow!("unsupported parser"))
}
