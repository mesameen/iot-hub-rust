use anyhow::{Result, anyhow};

use crate::{
    model::{self, DeviceDataType},
    parsers::Repo,
};

#[derive(Clone)]
pub struct TeltonikaParser;

/*
   Codec 8 Extended Data Protocol
*/
impl TeltonikaParser {
    pub fn new() -> Self {
        Self
    }
}

// login data
// Device Request: 	00 0F 38 36 36 39 30 37 30 35 33 33 37 33 34 36 39
// Server Response:	01
const TELTONIKA_LOGIN_IDENTIFIER: u8 = 0x01;

// location / avl data
// Device Request: 00 00 00 00 00 00 02 3D 8E [06]...
// Server Response: 06 => number of records accepted
const TELTONIKA_LOCATION_IDENTIFIER: &[u8] = &[0x00, 0x00, 0x00, 0x00];

impl Repo for TeltonikaParser {
    fn get_parser_name(&self) -> String {
        return "TELTONIKA".to_string();
    }
    fn get_device_id(&self, data: &[u8]) -> Result<String> {
        // Check minimum at least 17 bytes from data
        if data.len() < 17 {
            return Err(anyhow!("Invalid data sent by device."));
        }
        // IMEI starts at [2] and length is 15
        let imei_bytes = &data[2..17];
        // Convert ASCII bytes to String
        match str::from_utf8(imei_bytes) {
            Ok(imei) => Ok(imei.to_string()),
            Err(e) => Err(anyhow!("Failed to retrieve imei. Error: {}", e)),
        }
    }
    fn get_data_type(&self, data: &[u8]) -> Result<model::DeviceDataType> {
        if data.starts_with(TELTONIKA_LOCATION_IDENTIFIER) {
            Ok(DeviceDataType::LocationData)
        } else {
            Err(anyhow!("unknown data sent"))
        }
    }
    fn is_ack_required(&self, data_type: &model::DeviceDataType) -> bool {
        match data_type {
            DeviceDataType::Login | DeviceDataType::LocationData => true,
            DeviceDataType::CommandResponse | DeviceDataType::Heartbeat => false,
        }
    }
    fn get_ack_response(&self, data_type: &model::DeviceDataType, data: &[u8]) -> Result<Vec<u8>> {
        let mut response: Vec<u8> = Vec::new();
        // if ack isn't required return immediately
        if !self.is_ack_required(data_type) {
            return Err(anyhow!("unsupported acknowledgemnt"));
        }
        match data_type {
            DeviceDataType::Login => {
                response.push(0x01); // Default ACK for login from teltonika
                return Ok(response);
            }
            DeviceDataType::Heartbeat => {
                return Ok(response);
            }
            DeviceDataType::LocationData => {
                // 9th record represents the number of data records send by device same value sending as ACK
                response.push(data[9]);
                return Ok(response);
            }
            _ => {
                return Err(anyhow!("unsupported acknowledgemnt"));
            }
        }
    }
    fn check_crc(&self, data: &[u8]) -> Result<bool> {
        Ok(true) // TODO: check crc by comparing the data
    }
}
