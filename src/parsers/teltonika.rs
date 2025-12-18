use anyhow::{Result, anyhow};
use crc::{Algorithm, CRC_16_MODBUS, Crc};
use hex;

use crate::{
    iot::common::v1::Command,
    model::{self, DeviceResponse, FromDeviceDataType},
    parsers::Repo,
    util,
};

#[derive(Clone)]
pub struct TeltonikaParser {
    pub parser_info: model::ParserInfo,
}

/*
   Codec 8 Extended Data Protocol
*/
impl TeltonikaParser {
    pub fn new() -> Self {
        Self {
            parser_info: model::ParserInfo {
                name: "TELTONIKA".to_string(),
                has_login_support: true,
                ..Default::default()
            },
        }
    }
    fn is_ack_required(&self, data_type: &model::FromDeviceDataType) -> bool {
        match data_type {
            FromDeviceDataType::Login | FromDeviceDataType::LocationData => true,
            _ => false,
        }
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

// 8E is location data
const TELTONIKA_CODEC8E_IDENTIFIER: u8 = 0x8E;
// 0C COMMAND Response
const TELTONIKA_CODEC12_IDENTIFIER: u8 = 0x0C;

impl Repo for TeltonikaParser {
    fn get_parser_info(&self) -> model::ParserInfo {
        return self.parser_info.clone();
    }
    fn get_imei(&self, data: &[u8]) -> Result<String> {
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
    fn get_data_type(&self, data: &[u8]) -> Result<model::FromDeviceDataType> {
        // 9th poistion represents the codecid
        if data.len() < 9 {
            return Err(anyhow!("corrupted data"));
        }
        if data[8] == TELTONIKA_CODEC8E_IDENTIFIER {
            Ok(FromDeviceDataType::LocationData)
        } else if data[8] == TELTONIKA_CODEC12_IDENTIFIER {
            Ok(FromDeviceDataType::CommandResponse)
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
            return Err(anyhow!("unsupported acknowledgemnt"));
        }
        match data_type {
            FromDeviceDataType::Login => {
                response.push(TELTONIKA_LOGIN_IDENTIFIER); // Default ACK for login from teltonika
                return Ok(DeviceResponse {
                    data: response,
                    ..Default::default()
                });
            }
            FromDeviceDataType::LocationData => {
                // 10th record represents the number of data records send by device same value sending as ACK
                // 00 00 00 00 00 00 00 4A 8E [01] 00 00 01 6B 41 ....
                response.push(data[9]);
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
        let device_data_length = data.len();
        let crc_received_bytes = &data[device_data_length - 4..];
        let crc_received = u16::from_be_bytes(crc_received_bytes[2..4].try_into()?); // last 2 bytes

        let mut crc = 0x0000u16;
        for &byte in &data[8..device_data_length - 4] {
            // skip preamble(4) + data_length(4) + crc(4)
            crc ^= byte as u16;
            for _ in 0..8 {
                if crc & 0x0001 != 0 {
                    crc = (crc >> 1) ^ 0xA001;
                } else {
                    crc >>= 1;
                }
            }
        }
        if crc_received != crc {
            return Err(anyhow!(
                "CRC mismatch: received {:X}, calculated {:X}",
                crc_received,
                crc
            ));
        }
        Ok(true) // TODO: check crc by comparing the data
    }

    fn get_command(&self, command: Command) -> Result<Vec<u8>> {
        if command.data.is_empty() {
            return Err(anyhow!("Command data cannot be empty"));
        }

        let mut data = Vec::new();

        // 1. Preamble (4 bytes)
        data.extend_from_slice(&[0u8; 4]);

        // 2. Placeholder for total data size (4 bytes)
        data.extend_from_slice(&[0u8; 4]);

        // === Codec body starts ===
        let mut codec_body = Vec::new();

        // 3. Codec ID (12)
        codec_body.push(TELTONIKA_CODEC12_IDENTIFIER);

        // 4. Command Quantity 1
        codec_body.push(0x01);

        // 5. Command Type (0x05 = command) 05 means request, 06 means command response
        codec_body.push(0x05);

        // 6. Command size (4 bytes, big-endian)
        let cmd_bytes = command.data.as_bytes();
        codec_body.extend_from_slice(&(cmd_bytes.len() as u32).to_be_bytes());

        // 7. Command itself
        codec_body.extend_from_slice(&cmd_bytes);

        // 8. Command Quantity 2
        codec_body.push(0x01);

        // 9. CRC16/IBM (ARC) on codec body
        let crc_calc = Crc::<u16>::new(&CRC16_IBM);
        let crc = crc_calc.checksum(&codec_body);
        let crc_bytes = crc.to_be_bytes();

        // 10. Data size = len(codec body) + 2 (CRC) (4 bytes big-endian)
        // 1 (code id) + 1 (cmd quantity) + 4 (cmd length) + N (actual cmd bytes) + 1 (cmd quantity 1)
        let data_size = (8 + cmd_bytes.len()) as u32;
        data[4..8].copy_from_slice(&data_size.to_be_bytes());

        // 11. Append codec body
        data.extend_from_slice(&codec_body);
        // 12. 00 00 bytes for crc (2)
        data.extend_from_slice(&[0x00, 0x00]);
        // 13. actual crc bytes (2)
        data.extend_from_slice(&crc_bytes);

        Ok(data)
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
}
pub const CRC16_IBM: Algorithm<u16> = Algorithm {
    width: 16,
    poly: 0x8005,    // Polynomial (reversed 0xA001)
    init: 0x0000,    // Initial value
    refin: true,     // Reflect input
    refout: true,    // Reflect output
    xorout: 0x0000,  // Final XOR
    check: 0xBB3D,   // Known check value for "123456789"
    residue: 0x0000, // Residue (for validation)
};

#[cfg(test)]
mod tests {
    use crate::{
        iot::common::v1::Command,
        parsers::{Repo, TeltonikaParser},
        util,
    };

    #[test]
    fn test_get_command() {
        let parser = TeltonikaParser::new();
        let response = parser
            .get_command(Command {
                imei: "abc".to_string(),
                data: "getinfo".to_string(),
                is_response_required: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            util::encode_hex(&response),
            "000000000000000F0C010500000007676574696E666F0100004312"
        ); // getinfo

        let response = parser
            .get_command(Command {
                imei: "abc".to_string(),
                data: "getio".to_string(),
                is_response_required: true,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(
            util::encode_hex(&response),
            "000000000000000D0C010500000005676574696F01000000CB"
        ); // getio
    }
}
