use crate::parsers::{self, *};

const JIMIIOT_PROTOCOL_IDENTIFIER_PREFIXES: &[u8; 2] = &[0x78, 0x78];

// get_parser_type returns the parser implementation
pub fn get_parser_type(data: &[u8]) -> Result<Box<dyn Manager>, String> {
    // Jimi IOT Parser
    if data.starts_with(JIMIIOT_PROTOCOL_IDENTIFIER_PREFIXES) {
        return Ok(Box::new(parsers::jimiiot::Parser::new()));
    }
    Err("unsupported parser".to_string())
}
