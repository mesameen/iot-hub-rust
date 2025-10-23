// encode_hex encodes the given hexa byte array to hex string
pub fn encode_hex(data: &[u8]) -> String {
    // let hex_str = hex::encode_upper(data);
    // return hex_str;
    data.iter()
        .map(|b| format!("{:02X}", b))
        .collect::<Vec<_>>()
        .join(" ")
}
