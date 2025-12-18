use std::fmt::Display;

use tokio::time::Instant;

use crate::iot::common::v1::Command;

// FromDeviceDataType represents data sent by device
#[derive(Debug, PartialEq)]
pub enum FromDeviceDataType {
    Login,                // May expect Login Ack, no need to proceed further
    Heartbeat,            // May expect Heartbeat Ack, no need to proceed further
    LocationData,         // May expect Location data Ack, need to proceed further like parsing
    CommandResponse, // May expect Command data Ack, need to proceed further like retrieving the command response
    SubscriptionResponse, // After sending subscritpion request devices respond back with acceptance
    AlarmData,       // Alarm data
    FileGenNotifData, // Media file generation notification data like Howen devices
}

impl Display for FromDeviceDataType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            FromDeviceDataType::Login => "Login",
            FromDeviceDataType::Heartbeat => "Heartbeat",
            FromDeviceDataType::LocationData => "LocationData",
            FromDeviceDataType::CommandResponse => "CommandResponse",
            FromDeviceDataType::SubscriptionResponse => "SubscriptionResponse",
            FromDeviceDataType::AlarmData => "AlarmData",
            FromDeviceDataType::FileGenNotifData => "FileGenNotifData",
        };
        write!(f, "{}", s)
    }
}

// ToDeviceDataType represents data type sending to device
#[derive(Debug, PartialEq)]
pub enum ToDeviceDataType {
    LoginAck,            // May expect Login Ack, no need to proceed further
    HeartbeatAck,        // May expect Heartbeat Ack, no need to proceed further
    LocationDataAck,     // May expect Location data Ack, need to proceed further like parsing
    Command, // May expect Command data Ack, need to proceed further like retrieving the command response
    SubscriptionRequest, // After sending subscritpion request devices respond back with acceptance
    AlarmAck,
}

impl Display for ToDeviceDataType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            ToDeviceDataType::LoginAck => "LoginAck",
            ToDeviceDataType::HeartbeatAck => "HeartbeatAck",
            ToDeviceDataType::LocationDataAck => "LocationDataAck",
            ToDeviceDataType::Command => "Command",
            ToDeviceDataType::SubscriptionRequest => "SubscriptionRequest",
            ToDeviceDataType::AlarmAck => "AlarmAck",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone, Default)]
pub struct CommandInfo {
    pub data: Vec<u8>,
    pub command: Command,
    pub sent_at: Option<Instant>,
}

#[derive(Debug, Clone, Default)]
pub struct DeviceResponse {
    pub data: Vec<u8>,
    pub subscriptions: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, Default)]
pub struct ParserInfo {
    // parser name
    pub name: String,
    // has_login_data defines
    pub has_login_support: bool,
    pub login_ack_required: bool,
    pub location_ack_required: bool,
    pub heartbeat_ack_required: bool,
    pub command_response_ack_required: bool,
}
