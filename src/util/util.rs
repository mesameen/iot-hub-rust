use anyhow::{Result, anyhow};

// encode_hex encodes the given hexa byte array to hex string
pub fn encode_hex(data: &[u8]) -> String {
    let hex_str = hex::encode_upper(data);
    return hex_str;
    // data.iter()
    //     .map(|b| format!("{:02X}", b))
    //     .collect::<Vec<_>>()
    //     .join(" ")
}

// decode_hex_str decodes the given hex string to hex bytes array
pub fn decode_hex_str(data_str: &str) -> Result<Vec<u8>> {
    hex::decode(data_str).map_err(|e| anyhow!("Failed to decode hex string: {}", e))
}

#[cfg(test)]
mod tests {
    use crate::util::encode_hex;

    #[test]
    fn test_encode_hex_empty() {
        let data: Vec<u8> = vec![];
        assert_eq!(encode_hex(&data), "");
    }

    #[test]
    fn test_encode_hex_values() {
        let data = vec![0x00u8, 0x0F, 0xA5, 0xFF];
        assert_eq!(encode_hex(&data), "000FA5FF");
    }
}
