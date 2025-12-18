use std::env;

use config::{Config as ConfigBuilder, Environment, File};
use once_cell::sync::Lazy;

use crate::config::AppConfig;

static CONFIG: Lazy<AppConfig> = Lazy::new(|| {
    // Load from config.toml and environment variables
    let mut cfg: AppConfig = ConfigBuilder::builder()
        .add_source(File::with_name("config.toml").required(false))
        .add_source(Environment::with_prefix("APP").separator("_"))
        .build()
        .and_then(|c| c.try_deserialize::<AppConfig>())
        .unwrap_or_else(|e| {
            eprintln!("Failed to load configuration. Error: {}", e);
            panic!("Invalid configuration");
        });

    match env::var("HOSTNAME") {
        Ok(pod_name) => {
            println!("Overriding pod_name from HOSTNAME env: {}", pod_name);
            cfg.common.pod_name = pod_name;
        }
        Err(e) => eprintln!("HOSTNAME environment variable not found: {}", e),
    }
    dbg!(&cfg);
    cfg
});

pub fn get_config() -> &'static AppConfig {
    &CONFIG
}
