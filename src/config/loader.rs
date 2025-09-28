use config::{Config as ConfigBuilder, Environment, File};
use once_cell::sync::Lazy;

use crate::config::AppConfig;

static CONFIG: Lazy<AppConfig> = Lazy::new(|| {
    let builder = ConfigBuilder::builder()
        .add_source(File::with_name("config.toml").required(false)) // panic if missed
        .add_source(Environment::with_prefix("APP").separator("__")); // end override

    // Try to build and deserialize, panic if anything fails
    match builder
        .build()
        .and_then(|c| c.try_deserialize::<AppConfig>())
    {
        Ok(cfg) => {
            dbg!(&cfg);
            cfg
        }
        Err(e) => {
            eprintln!("Failed to load the configuration. Error: {}", e);
            panic!("Invalid configuration")
        }
    }
});

pub fn get_config() -> &'static AppConfig {
    &CONFIG
}
