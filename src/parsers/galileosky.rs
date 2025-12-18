use anyhow::{Result, anyhow};
use crc16::{MODBUS, State};

use crate::{
    model::{self, DeviceResponse, FromDeviceDataType},
    parsers::Repo,
};

pub struct GalileoSkyParser {
    pub parser_info: model::ParserInfo,
}

impl GalileoSkyParser {
    pub fn new() -> Self {
        Self {
            parser_info: model::ParserInfo {
                name: "GALILEOSKY".to_string(),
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
    /// Compute CRC16-MODBUS and return as little-endian byte array
    fn get_crc(&self, data: &[u8]) -> [u8; 2] {
        // Compute CRC16
        let crc = State::<MODBUS>::calculate(data);
        // Convert to little-endian byte array
        crc.to_le_bytes()
    }
}

impl Repo for GalileoSkyParser {
    fn get_parser_info(&self) -> model::ParserInfo {
        self.parser_info.clone()
    }
    fn get_imei(&self, data: &[u8]) -> Result<String> {
        // At least header(1) + length (2) + tag(1) + imei(15)
        if data.len() < 19 {
            return Err(anyhow!("Device data is too short to retireve DeviceID"));
        }
        let mut i = 3; //skip header(1) + length(2)
        while i < data.len() {
            let tag = data[i];
            i += 1; // current value
            match tag {
                0x03 => {
                    // IMEI tag 15 bytes
                    let imei_bytes = &data[i..i + 15];
                    let imei = String::from_utf8(imei_bytes.to_vec())?;
                    return Ok(imei);
                }
                // skip known fixed-length tags
                0x01 => i += 1, // device type
                0x02 => i += 1, // firmware version
                0x04 => i += 2, // device number
                _ => {
                    // Unknown tag
                    return Err(anyhow!("Unknown tag: {:02X}", tag));
                }
            }
        }
        Ok("".to_string())
    }
    fn get_data_type(&self, data: &[u8]) -> Result<model::FromDeviceDataType> {
        /*
            Note: For Galilio sky can't differentiate login and location data anyhow first record from device considers as login
            and subsequent data is considered as Location data
        */
        Ok(FromDeviceDataType::LocationData)
    }
    fn check_crc(&self, data: &[u8]) -> Result<bool> {
        if data.len() < 2 {
            return Ok(false);
        }
        let crc_received = [data[data.len() - 2], data[data.len() - 1]];
        let crc_calculated = self.get_crc(&data[..data.len() - 2]);
        Ok(crc_received == crc_calculated)
    }
    fn get_command_response(&self, data: &[u8]) -> Result<String> {
        Ok("".to_string())
    }
    fn get_device_response(
        &self,
        data_type: &model::FromDeviceDataType,
        data: &[u8],
    ) -> Result<model::DeviceResponse> {
        let mut response: Vec<u8> = Vec::new();
        // if ack isn't required return immediately
        if !self.is_ack_required(data_type) {
            return Err(anyhow!("acknowledgemnt isn't needed for {}", data_type));
        }

        // Same repsonse for each data packet sent by device
        // 0x02
        response.push(0x02);
        // CRC of recieved data
        response.extend_from_slice(&data[data.len() - 2..]);

        Ok(DeviceResponse {
            data: response,
            ..Default::default()
        })
    }
    fn get_command(&self, command: crate::iot::common::v1::Command) -> Result<Vec<u8>> {
        let mut packet = Vec::new();

        // Header
        packet.push(0x01);

        // Placeholder for length (2 bytes), will fill later
        packet.push(0x00);
        packet.push(0x00);

        // Tag 03 - IMEI
        packet.push(0x03);
        packet.extend_from_slice(command.imei.as_bytes());

        // Tag 04 - Device Number
        packet.push(0x04);
        packet.extend_from_slice(&[0x00, 0x00]);

        // Tag E0 - Command Number
        packet.push(0xE0);
        packet.extend_from_slice(&[0x00, 0x00, 0x00, 0x00]);

        // Tag E1 - Command Text
        packet.push(0xE1);
        // Length of the command
        packet.push(command.data.len() as u8);
        packet.extend_from_slice(command.data.as_bytes());

        // Fill length (length doesn't include header(1) + length itself(2))
        let length = (packet.len() - 3) as u16;
        packet[1..3].copy_from_slice(&length.to_le_bytes());

        // Calculate CRC16-MODBUS over the packet so far
        let crc = self.get_crc(&packet);
        packet.extend_from_slice(&crc);

        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use crate::{
        iot::common::v1::Command,
        parsers::{GalileoSkyParser, Repo},
        util,
    };

    #[test]
    fn test_get_imei() {
        let data_str = "011780011102DF03383638323034303035363437383338043200869C";
        let parser = GalileoSkyParser::new();
        let data = util::decode_hex_str(data_str)
            .expect("Failed to decode the login request data from hex string");
        let imei = parser.get_imei(&data).expect("Failed to retireve imei");
        assert_eq!(imei, "868204005647838");
    }

    #[test]
    fn test_crc() {
        let data_str = "011780011102DF03383638323034303035363437383338043200869C";
        let parser = GalileoSkyParser::new();
        let data = util::decode_hex_str(data_str)
            .expect("Failed to decode the login request data from hex string");
        let valid = parser.check_crc(&data).expect("Failed to check crc");
        assert_eq!(valid, true);
    }

    #[test]
    fn test_device_ack() {
        let data_str = "011780011102DF03383638323034303035363437383338043200869C";
        let parser = GalileoSkyParser::new();
        let data = util::decode_hex_str(data_str)
            .expect("Failed to decode the login request data from hex string");
        let data_type = parser
            .get_data_type(&data)
            .expect("Failed to get data type");
        let res = parser
            .get_device_response(&data_type, &data)
            .expect("Failed to get device response");
        assert_eq!(res.data, &[0x02, 0x86, 0x9C]);
    }

    #[test]
    fn test_get_command() {
        let parser = GalileoSkyParser::new();
        let data = parser
            .get_command(Command {
                data: "status".to_string(),
                imei: "868204005647838".to_string(),
                ..Default::default()
            })
            .expect("Failed to get command bytes");
        let cmd_str = util::encode_hex(&data);
        assert_eq!(
            cmd_str,
            "01200003383638323034303035363437383338040000E000000000E1067374617475735022"
        );
    }

    #[test]
    fn test_get_command_response() {
        let data = "01910003383638323034303035363437383338043200E000000000E177446576353020536F66743D323233205061636B3D31313620546D44743D30303A32343A313420312E30312E3030205065723D3130204E61763D323535204C61743D302E303030303030204C6F6E3D302E303030303030205370643D302E302048444F503D302E3020536174436E743D3020413D302E30309795";
    }
}
