use anyhow::{Result, anyhow};

use crate::{
    config, constants,
    iot::common::v1::Command,
    model::{self, DeviceResponse},
    parsers::*,
};

const TELTONIKA_PROTOCOL_IDENTIFIER_PREFIXES: &[u8; 2] = &[0x00, 0x0F];
const HOWEN_PROTOCOL_IDENTIFIER_PREFIXS: &[u8; 1] = &[0x48];
const GALILEOSKY_PROTOCOL_IDENTIFIER_PREFIXS: &[u8; 1] = &[0x01];

pub trait Repo: Sync + Send {
    // get_parser_info returns parser info
    fn get_parser_info(&self) -> model::ParserInfo;
    // get_imei returns imei string and error
    fn get_imei(&self, data: &[u8]) -> Result<String>;
    // check_crc checks the data recieved over tcp is correct or not by comparing CRC
    fn check_crc(&self, data: &[u8]) -> Result<bool>;
    // get_data_type identifies the data type sent by device
    fn get_data_type(&self, data: &[u8]) -> Result<model::FromDeviceDataType>;
    // get_device_response returns the data which either data publishing it to parse or data supposed to send back to device like ack
    fn get_device_response(
        &self,
        data_type: &model::FromDeviceDataType,
        data: &[u8],
    ) -> Result<DeviceResponse>;
    // get_command frames the command data for sending to device
    fn get_command(&self, command: Command) -> Result<Vec<u8>>;
    // get_command_response reads the response and returns the response
    fn get_command_response(&self, data: &[u8]) -> Result<String>;
}

// get_parser_type returns the parser implementation
pub fn get_parser_type(data: &[u8]) -> Result<Box<dyn Repo>> {
    let conf = config::get_config();
    match conf.common.parser_type.as_str() {
        constants::PARSER_TYPE_RUPTELA => Ok(Box::new(RuptelaParser::new())),
        constants::PARSER_TYPE_GENERIC => {
            // Jimi IOT Parser
            if data.starts_with(TELTONIKA_PROTOCOL_IDENTIFIER_PREFIXES) {
                return Ok(Box::new(TeltonikaParser::new()));
            } else if data.starts_with(HOWEN_PROTOCOL_IDENTIFIER_PREFIXS) {
                return Ok(Box::new(HowenParser::new()));
            } else if data.starts_with(GALILEOSKY_PROTOCOL_IDENTIFIER_PREFIXS) {
                return Ok(Box::new(GalileoSkyParser::new()));
            } else {
                return Err(anyhow!("unimplemented parser data recieved"));
            }
        }
        other => Err(anyhow!("unsupported parser configured: {}", other)),
    }
}
