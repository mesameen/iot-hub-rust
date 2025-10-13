use anyhow::Result;

pub trait Manager: Send {
    // get_device_id returns deviceid string and erroor
    fn get_device_id(&self, data: &[u8]) -> Result<String>;
    // check_crc checks the data recieved over tcp is correct or not by comparing CRC
    fn check_crc(&self, data: &[u8]) -> Result<bool>;
    // get_data_type identifies the data type sent by device
    fn get_data_type(&self, device_id: String, data: &[u8]) -> Result<String>;
}
