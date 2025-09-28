use serde::Deserialize;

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
pub struct AppConfig {
    pub server: ServerConfig,
    pub events: EventsConfig,
    pub logging: LoggingConfig,
}
