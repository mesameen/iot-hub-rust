use std::str;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CommonConfig {
    pub app_name: String,
    pub parser_type: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct ServerConfig {
    pub address: String,
    pub read_buffer_size: u64,
    pub idle_timeout_secs: u64,
    pub max_clients: u64,
}

#[derive(Debug, Deserialize)]
pub struct EventsConfig {
    pub channel_capacity: u64,
}

#[derive(Debug, Deserialize)]
pub struct LoggingConfig {
    pub level: String,
    pub format: String,
}

#[derive(Debug, Deserialize)]
pub struct IotHubServiceConfig {
    pub address: String,
    pub no_of_connections: usize,
    pub pool_enabled: bool,
    pub is_local: bool,
}

#[derive(Debug, Deserialize)]
pub struct AppConfig {
    pub common: CommonConfig,
    pub server: ServerConfig,
    pub events: EventsConfig,
    pub logging: LoggingConfig,
    pub iot_hub_service: IotHubServiceConfig,
}
