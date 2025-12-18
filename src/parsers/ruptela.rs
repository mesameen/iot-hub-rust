use anyhow::{Result, anyhow};

use crate::{
    iot::common::v1::Command,
    model::{self, DeviceResponse, FromDeviceDataType},
    parsers::Repo,
};

#[derive(Clone)]
pub struct RuptelaParser {
    pub parser_info: model::ParserInfo,
}

impl RuptelaParser {
    pub fn new() -> Self {
        Self {
            parser_info: model::ParserInfo {
                name: "RUPTELA".to_string(),
                has_login_support: false,
                ..Default::default()
            },
        }
    }
    fn is_ack_required(&self, data_type: &model::FromDeviceDataType) -> bool {
        match data_type {
            FromDeviceDataType::LocationData => true,
            FromDeviceDataType::Heartbeat => true,
            _ => false,
        }
    }
}

impl Repo for RuptelaParser {
    fn get_parser_info(&self) -> model::ParserInfo {
        return self.parser_info.clone();
    }
    fn get_imei(&self, data: &[u8]) -> Result<String> {
        // Check minimum at least 17 bytes from data
        if data.len() < 10 {
            return Err(anyhow!("Invalid data sent by device."));
        }
        // IMEI starts at [2] and length is 15
        if let Ok(imei_bytes) = data[2..10].try_into() {
            let val = u64::from_be_bytes(imei_bytes);
            let c_id = val.to_string();
            return Ok(c_id);
        }
        return Err(anyhow!(
            "Invalid data sent by device. No imei retrieved from data"
        ));
    }
    fn get_data_type(&self, data: &[u8]) -> Result<model::FromDeviceDataType> {
        // 0x01 - Single data records
        // 0x44 - Extended protocol records
        if data[10] == 0x01 || data[10] == 0x44 {
            Ok(FromDeviceDataType::LocationData)
        } else if data[10] == 0x07 {
            // Command respons
            Ok(FromDeviceDataType::CommandResponse)
        } else if data[10] == 0x10 {
            // Heartbeat
            Ok(FromDeviceDataType::Heartbeat)
        } else {
            Err(anyhow!("unknown data sent"))
        }
    }
    fn get_device_response(
        &self,
        data_type: &model::FromDeviceDataType,
        data: &[u8],
    ) -> Result<DeviceResponse> {
        // if ack isn't required return immediately
        if !self.is_ack_required(data_type) {
            return Err(anyhow!("unsupported acknowledgemnt"));
        }
        let mut response: Vec<u8> = Vec::new();
        if data.len() < 10 {
            return Err(anyhow!("minimum 10 length for the data expected."));
        }
        match data_type {
            FromDeviceDataType::LocationData => {
                response.extend_from_slice(&[0x00, 0x02, 0x64, 0x01, 0x13, 0xBC]);
                return Ok(DeviceResponse {
                    data: response,
                    ..Default::default()
                });
            }
            FromDeviceDataType::Heartbeat => {
                response.extend_from_slice(&[0x00, 0x02, 0x74, 0x01, 0x86, 0x2D]);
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
        if data.len() < 12 {
            return Err(anyhow!("Data too short to contain CRC"));
        }

        // Last 4 bytes assumed to contain CRC (taking last 2 bytes as CRC)
        let data_for_crc = &data[2..data.len() - 2];
        let calc_crc = crc16_kermit(data_for_crc);
        let provided_crc = u16::from_be_bytes([data[data.len() - 2], data[data.len() - 1]]);
        if calc_crc != provided_crc {
            return Err(anyhow!(
                "CRC mismatch: received {:04X}, calculated {:04X}",
                calc_crc,
                provided_crc
            ));
        }
        Ok(true)
    }
    fn get_command(&self, command: Command) -> Result<Vec<u8>> {
        // 1. Build payload = [0x6C] + command_data bytes
        // let command_bytes = command.data.as_bytes();
        let mut payload = Vec::new();
        // Command ID
        payload.push(0x6C); // 0x6C command id to send same sms command via server
        // Command data
        payload.extend_from_slice(command.data.as_bytes());

        // 2. compute CRC over payload
        let crc = ruptella_crc16(&payload);

        let total_length = payload.len() as u16; // payload length

        let mut cmd = Vec::new();
        // Length field (big-endian)
        cmd.extend_from_slice(&total_length.to_be_bytes());

        // payload
        cmd.extend_from_slice(&payload);

        // CRC field (big-endian)
        cmd.extend_from_slice(&crc.to_be_bytes());

        Ok(cmd)
    }
    fn get_command_response(&self, data: &[u8]) -> Result<String> {
        // 0024 0003124D0AC0BB1C 07 [534554494F20636F6E66696775726174696F6E2064617461206F6B] C419
        let payload = String::from_utf8_lossy(&data[11..data.len() - 2]).to_string();
        Ok(payload)
    }
}

/**
* CRC-CCITT (Kermit)
* test data source http://www.lammertbies.nl/comm/info/crc-calculation.html
 */
fn crc16_kermit(data: &[u8]) -> u16 {
    let mut crc: u16 = 0x0000; // Initial value for Kermit
    let poly: u16 = 0x8408; // Reversed 0x1021

    for &byte in data.iter() {
        crc ^= byte as u16;
        for _ in 0..8 {
            let carry = crc & 1;
            crc >>= 1;
            if carry != 0 {
                crc ^= poly;
            }
        }
    }
    crc
}

/// Ruptella "CRC-16 Rec" with polynomial 0x8428
fn ruptella_crc16(data: &[u8]) -> u16 {
    let mut crc: u16 = 0;
    let poly: u16 = 33800; // 0x8428

    for &byte in data {
        crc ^= byte as u16;

        for _ in 0..8 {
            let carry = crc & 1;
            crc >>= 1;

            if carry != 0 {
                crc ^= poly;
            }
        }
    }

    crc
}

#[cfg(test)]
mod tests {
    use crate::{
        iot::common::v1::Command,
        model::FromDeviceDataType,
        parsers::{Repo, RuptelaParser},
        util,
    };

    #[test]
    fn test_get_imei() {
        // let loc_data_hex_str = "0335000315285D63E80301011E386D4448000080000000800000008000FFFFFFFFFFFF0700000000691EBC45000080000000800000008000FFFFFFFFFFFF0700000000691EBC7C000080000000800000008000FFFFFFFFFFFF0700000000691EBCB8000080000000800000008000FFFFFFFFFFFF0700000000691EBCF4000080000000800000008000FFFFFFFFFFFF0700000000691EBD30000080000000800000008000FFFFFFFFFFFF0700000000691EBD6C000080000000800000008000FFFFFFFFFFFF0700000000691EBDA8000080000000800000008000FFFFFFFFFFFF0700000000691EBDE4000080000000800000008000FFFFFFFFFFFF0700000000691EBE22000080000000800000008000FFFFFFFFFFFF0700000000691EBE5C000080000000800000008000FFFFFFFFFFFF0700000000691EBE98000080000000800000008000FFFFFFFFFFFF0700000000691EBED4000080000000800000008000FFFFFFFFFFFF0700000000691EBF10000080000000800000008000FFFFFFFFFFFF0700000000691EBF4C000080000000800000008000FFFFFFFFFFFF0700000000691EBF88000080000000800000008000FFFFFFFFFFFF0700000000691EBFC4000080000000800000008000FFFFFFFFFFFF0700000000691EC000000080000000800000008000FFFFFFFFFFFF0700000000691EC03D000080000000800000008000FFFFFFFFFFFF0700000000691EC078000080000000800000008000FFFFFFFFFFFF0700000000691EC0B4000080000000800000008000FFFFFFFFFFFF0700000000691EC0F0000080000000800000008000FFFFFFFFFFFF0700000000691EC12C000080000000800000008000FFFFFFFFFFFF0700000000691EC168000080000000800000008000FFFFFFFFFFFF0700000000691EC1A4000080000000800000008000FFFFFFFFFFFF0700000000691EC1E0000080000000800000008000FFFFFFFFFFFF0700000000691EC21C000080000000800000008000FFFFFFFFFFFF0700000000691EC258000080000000800000008000FFFFFFFFFFFF0700000000691EC294000080000000800000008000FFFFFFFFFFFF0700000000691EC2D0000080000000800000008000FFFFFFFFFFFF0700000000D514";
        // let loc_data_hex_str = "0092000315285D63E80301000569204757000080000000800000008000FFFFFFFFFFFF07000000006920475C000080000000800000008000FFFFFFFFFFFF070000000069204762000080000000800000008000FFFFFFFFFFFF070000000069204766000080000000800000008000FFFFFFFFFFFF07000000006920476B000080000000800000008000FFFFFFFFFFFF070000000010BD";
        let loc_data_hex_str =
            "0026000315285D63E80301000169204770000080000000800000008000FFFFFFFFFFFF07000000006752";
        let parser = RuptelaParser::new();
        // decode the hex request
        let data = util::decode_hex_str(loc_data_hex_str)
            .expect("Failed to decode the login request from hex string");
        let imei = parser.get_imei(&data).expect("Failed to get imei");
        assert_eq!(imei, "867688039835651".to_string())
    }

    #[test]
    fn test_get_ack_response() {
        let loc_data_hex_str = "0335000315285D63E80301011E386D4448000080000000800000008000FFFFFFFFFFFF0700000000691EBC45000080000000800000008000FFFFFFFFFFFF0700000000691EBC7C000080000000800000008000FFFFFFFFFFFF0700000000691EBCB8000080000000800000008000FFFFFFFFFFFF0700000000691EBCF4000080000000800000008000FFFFFFFFFFFF0700000000691EBD30000080000000800000008000FFFFFFFFFFFF0700000000691EBD6C000080000000800000008000FFFFFFFFFFFF0700000000691EBDA8000080000000800000008000FFFFFFFFFFFF0700000000691EBDE4000080000000800000008000FFFFFFFFFFFF0700000000691EBE22000080000000800000008000FFFFFFFFFFFF0700000000691EBE5C000080000000800000008000FFFFFFFFFFFF0700000000691EBE98000080000000800000008000FFFFFFFFFFFF0700000000691EBED4000080000000800000008000FFFFFFFFFFFF0700000000691EBF10000080000000800000008000FFFFFFFFFFFF0700000000691EBF4C000080000000800000008000FFFFFFFFFFFF0700000000691EBF88000080000000800000008000FFFFFFFFFFFF0700000000691EBFC4000080000000800000008000FFFFFFFFFFFF0700000000691EC000000080000000800000008000FFFFFFFFFFFF0700000000691EC03D000080000000800000008000FFFFFFFFFFFF0700000000691EC078000080000000800000008000FFFFFFFFFFFF0700000000691EC0B4000080000000800000008000FFFFFFFFFFFF0700000000691EC0F0000080000000800000008000FFFFFFFFFFFF0700000000691EC12C000080000000800000008000FFFFFFFFFFFF0700000000691EC168000080000000800000008000FFFFFFFFFFFF0700000000691EC1A4000080000000800000008000FFFFFFFFFFFF0700000000691EC1E0000080000000800000008000FFFFFFFFFFFF0700000000691EC21C000080000000800000008000FFFFFFFFFFFF0700000000691EC258000080000000800000008000FFFFFFFFFFFF0700000000691EC294000080000000800000008000FFFFFFFFFFFF0700000000691EC2D0000080000000800000008000FFFFFFFFFFFF0700000000D514";
        let parser = RuptelaParser::new();
        // decode the hex request
        let data = util::decode_hex_str(loc_data_hex_str)
            .expect("Failed to decode the heartbeat request from hex string");
        let ack = parser
            .get_device_response(&FromDeviceDataType::LocationData, &data)
            .expect("Failed to get ack response from get_ack_response");
        assert_eq!(ack.data, &[0x00, 0x02, 0x64, 0x01, 0x13, 0xBC])
    }

    #[test]
    fn test_check_crc() {
        // 03 35 00 [03] 15 28 5D 63 E8 03 01 01 1E 38 6D [44]
        let loc_data_hex_str = "0335000315285D63E80301011E386D4448000080000000800000008000FFFFFFFFFFFF0700000000691EBC45000080000000800000008000FFFFFFFFFFFF0700000000691EBC7C000080000000800000008000FFFFFFFFFFFF0700000000691EBCB8000080000000800000008000FFFFFFFFFFFF0700000000691EBCF4000080000000800000008000FFFFFFFFFFFF0700000000691EBD30000080000000800000008000FFFFFFFFFFFF0700000000691EBD6C000080000000800000008000FFFFFFFFFFFF0700000000691EBDA8000080000000800000008000FFFFFFFFFFFF0700000000691EBDE4000080000000800000008000FFFFFFFFFFFF0700000000691EBE22000080000000800000008000FFFFFFFFFFFF0700000000691EBE5C000080000000800000008000FFFFFFFFFFFF0700000000691EBE98000080000000800000008000FFFFFFFFFFFF0700000000691EBED4000080000000800000008000FFFFFFFFFFFF0700000000691EBF10000080000000800000008000FFFFFFFFFFFF0700000000691EBF4C000080000000800000008000FFFFFFFFFFFF0700000000691EBF88000080000000800000008000FFFFFFFFFFFF0700000000691EBFC4000080000000800000008000FFFFFFFFFFFF0700000000691EC000000080000000800000008000FFFFFFFFFFFF0700000000691EC03D000080000000800000008000FFFFFFFFFFFF0700000000691EC078000080000000800000008000FFFFFFFFFFFF0700000000691EC0B4000080000000800000008000FFFFFFFFFFFF0700000000691EC0F0000080000000800000008000FFFFFFFFFFFF0700000000691EC12C000080000000800000008000FFFFFFFFFFFF0700000000691EC168000080000000800000008000FFFFFFFFFFFF0700000000691EC1A4000080000000800000008000FFFFFFFFFFFF0700000000691EC1E0000080000000800000008000FFFFFFFFFFFF0700000000691EC21C000080000000800000008000FFFFFFFFFFFF0700000000691EC258000080000000800000008000FFFFFFFFFFFF0700000000691EC294000080000000800000008000FFFFFFFFFFFF0700000000691EC2D0000080000000800000008000FFFFFFFFFFFF0700000000D514";
        // decode the hex request
        let data = util::decode_hex_str(loc_data_hex_str)
            .expect("Failed to decode the heartbeat request from hex string");
        let parser = RuptelaParser::new();
        let is_crc_correct = parser.check_crc(&data).expect("Failed to get crc");
        assert_eq!(is_crc_correct, true, "crc isn't valid")
    }

    #[test]
    fn test_other_data() {
        // 00 26 00 [03] 15 28 5D 63 E8 03 01 00 [01] 692008A7000080000000800000008000FFFFFFFFFFFF0700000000FB78
        let other_data =
            "0026000315285D63E803010001692008A7000080000000800000008000FFFFFFFFFFFF0700000000FB78";
    }

    #[test]
    fn test_get_command() {
        let parser = RuptelaParser::new();
        let cmd_data_bytes = parser
            .get_command(Command {
                imei: "867688039835651".to_string(),
                data: "getcfg".to_string(),
                ..Default::default()
            })
            .expect("Failed to get command data from the passed command");
        let cmd_data = util::encode_hex(&cmd_data_bytes);
        assert_eq!("00076C676574636667ED24", cmd_data);

        let cmd_data_bytes = parser
            .get_command(Command {
                imei: "867688039835651".to_string(),
                data: "setio 2,1".to_string(),
                ..Default::default()
            })
            .expect("Failed to get command data from the passed command");
        let cmd_data = util::encode_hex(&cmd_data_bytes);
        assert_eq!("000A6C736574696F20322C3159B9", cmd_data);
    }

    #[test]
    fn test_cmd_response() {
        let cmd_resp_str =
            "00240003124D0AC0BB1C07534554494F20636F6E66696775726174696F6E2064617461206F6BC419";
        let cmd_resp_bytes =
            util::decode_hex_str(cmd_resp_str).expect("Failed to convert response to bytes");
        let parser = RuptelaParser::new();
        let res = parser
            .get_command_response(&cmd_resp_bytes)
            .expect("Failed to get command response");
        assert_eq!("SETIO configuration data ok", res);

        let cmd_resp_str = "008E000315285D63E8030749443A3130302C76616C75653A303B2049443A3130312C76616C75653A6D326D3B2049443A3130322C76616C75653A3B2049443A3131302C76616C75653A6465762E696F746875622E72757074656C612E77696F743336302E636F6D3B2049443A3132302C76616C75653A383039303B206F746865722076616C756573206E6F74206669748B76";
        let cmd_resp_bytes =
            util::decode_hex_str(cmd_resp_str).expect("Failed to convert response to bytes");
        let res = parser
            .get_command_response(&cmd_resp_bytes)
            .expect("Failed to get command response");
        assert_eq!(
            "ID:100,value:0; ID:101,value:m2m; ID:102,value:; ID:110,value:dev.iothub.ruptela.wiot360.com; ID:120,value:8090; other values not fit",
            res
        );
    }
}
