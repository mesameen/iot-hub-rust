use crate::parsers::{self, *};

// get_parser_type returns the parser implementation
pub fn get_parser_type(data: &[u8]) -> Result<Box<dyn Manager>, String> {
    // Jimi IOT Parser
    if data.starts_with(parsers::jimiiot::JIMIIOT_PREFIXES) {
        return Ok(Box::new(parsers::jimiiot::Parser::new()));
    }
    Err("unsupported parser".to_string())
}
