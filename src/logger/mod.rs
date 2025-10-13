use std::sync::Once;
use tracing_subscriber::{filter::EnvFilter, fmt};

use crate::config;

static INIT: Once = Once::new();
pub fn init() {
    let conf = config::get_config();
    INIT.call_once(|| {
        let filter = EnvFilter::try_from_default_env()
            .unwrap_or_else(|_| EnvFilter::new(&conf.logging.level));
        let subscriber = fmt()
            .with_env_filter(filter)
            .with_target(false)
            // .with_line_number(true)
            // .with_file(true)
            .finish();

        tracing::subscriber::set_global_default(subscriber)
            .expect("Failed to set tracing subscriber");
        tracing::info!("Logging initialized with level: {}", conf.logging.level);
    });
}
