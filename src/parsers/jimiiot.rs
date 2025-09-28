use crate::parsers::traits::Manager;
pub struct Parser;

pub const JIMIIOT_PREFIXES: &[u8; 2] = &[0x78, 0x78];

impl Parser {
    pub fn new() -> Self {
        Parser
    }
}

impl Manager for Parser {
    fn get_device_id(&self, data: &[u8]) -> Result<String, String> {
        Ok("862476052991345".to_string()) // TODO: retrieve actual device id
    }
    fn check_crc(&self, data: &[u8]) -> Result<bool, String> {
        Ok(true) // TODO: check crc by comparing the data
    }
}
