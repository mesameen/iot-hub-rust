pub const DATA_RECIEVED_ARROW: &str = "====>";
pub const DATA_SENT_ARROW: &str = "<====";

// Based on the device data type need to send data to further processing like parsing
pub enum DeviceDataType {
    Login,           // May expect Login Ack, no need to proceed further
    Heartbeat,       // May expect Heartbeat Ack, no need to proceed further
    LocationData,    // May expect Location data Ack, need to proceed further like parsing
    CommandResponse, // May expect Command data Ack, need to proceed further like retrieving the command response
}
