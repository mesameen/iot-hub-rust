use anyhow::{Result, anyhow};

use crate::{
    config, constants, model,
    parsers::{self, *},
};

const JIMIIOT_PROTOCOL_IDENTIFIER_PREFIXES: &[u8; 2] = &[0x78, 0x78];
const TELTONIKA_PROTOCOL_IDENTIFIER_PREFIXES: &[u8; 2] = &[0x00, 0x0F];

pub trait Repo: Sync + Send {
    // get_parser_name returns the parser name
    fn get_parser_name(&self) -> String;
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
    let conf = config::get_config();
    match conf.common.parser_type.as_str() {
        constants::PARSER_TYPE_TELTONIKA => Ok(Box::new(TeltonikaParser::new())),
        constants::PARSER_TYPE_RUPTELA => Ok(Box::new(RuptelaParser::new())),
        constants::PARSER_TYPE_GENERIC => {
            // Jimi IOT Parser
            if data.starts_with(JIMIIOT_PROTOCOL_IDENTIFIER_PREFIXES) {
                return Ok(Box::new(JimiIOTParser::new()));
            } else if data.starts_with(TELTONIKA_PROTOCOL_IDENTIFIER_PREFIXES) {
                return Ok(Box::new(TeltonikaParser::new()));
            } else {
                return Err(anyhow!("unimplemented parser data recieved"));
            }
        }
        other => Err(anyhow!("unsupported parser configured: {}", other)),
    }
}
