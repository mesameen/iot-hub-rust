use std::str;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct CommonConfig {
    pub app_name: String,
    pub pod_name: String,
    pub parser_type: String,
    pub pubsub_name: String,
    pub cache_name: String,
    pub is_auth_enabled: bool,
    pub iot_hub_service_name: String,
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
}

#[derive(Debug, Deserialize)]
pub struct IotHubServiceConfig {
    pub address: String,
    pub no_of_connections: usize,
}

#[derive(Debug, Deserialize)]
pub struct NatsConfig {
    pub address: String,
    pub auth: String,
    pub commands_subject: String,
    pub stream_name: String,
    pub location_raw_subject: String,
    pub commands_response_subject: String,
    pub no_of_partions: usize,
}

#[derive(Debug, Deserialize)]
pub struct RedisConfig {
    pub address: String,
    pub registered_devices: String,
    pub pending_commands_prefix: String,
    pub device_listener_map: String,
}

#[derive(Debug, Deserialize)]
pub struct AppConfig {
    pub common: CommonConfig,
    pub server: ServerConfig,
    pub events: EventsConfig,
    pub logging: LoggingConfig,
    pub iot_hub_service: IotHubServiceConfig,
    pub nats: NatsConfig,
    pub redis: RedisConfig,
}
