pub trait Manager: Send {
    // get_device_id returns deviceid string and erroor
    fn get_device_id(&self, data: &[u8]) -> Result<String, String>;
    // check_crc checks the data recieved over tcp is correct or not by comparing CRC
    fn check_crc(&self, data: &[u8]) -> Result<bool, String>;
}
