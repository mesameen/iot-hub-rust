use std::{collections::HashMap, fmt::Debug};

use anyhow::{Result, anyhow};
use fred::bytes_utils::Str;
use tokio::sync::RwLock;
use tonic::async_trait;

use crate::{
    cache::RedisCache,
    config, constants,
    iot::common::v1::{Command, RegisteredDevice},
};

#[async_trait]
pub trait CacheRepo: Send + Sync + Debug {
    async fn authenticate_device(&self, imei: &str) -> Result<RegisteredDevice>;
    async fn get_device_commands(&self, imei: String) -> Result<Vec<Command>>;
    async fn remove_device_command(&self, imei: String) -> Result<()>;
    async fn update_device_listener_info(&self, imei: String, listener_name: String) -> Result<()>;
    async fn close(&mut self) -> Result<()>;
}

pub async fn new_cache_repo() -> Result<Box<dyn CacheRepo>> {
    let conf = config::get_config();
    match conf.common.cache_name.as_str() {
        constants::LOCAL => Ok(Box::new(LocalCache::new().await?)),
        constants::REDIS => Ok(Box::new(RedisCache::new().await?)),
        other => Err(anyhow!("Unsupported cache configured. {}", other)),
    }
}

#[derive(Debug)]
struct LocalCache {
    registered_devices: RwLock<HashMap<String, RegisteredDevice>>,
}

impl LocalCache {
    async fn new() -> Result<Self> {
        let mut devices = HashMap::new();
        devices.insert(
            "862476052991345".to_string(),
            RegisteredDevice {
                imei: "862476052991345".into(),
                device_type_id: 1,
                parser_id: 1,
                tenant_group_id: "1".into(),
                ..Default::default()
            },
        );
        return Ok(Self {
            registered_devices: RwLock::new(devices),
        });
    }
}

#[async_trait]
impl CacheRepo for LocalCache {
    async fn authenticate_device(&self, imei: &str) -> Result<RegisteredDevice> {
        let devices = self.registered_devices.read().await;
        let device = devices
            .get(imei)
            .ok_or_else(|| anyhow!("Device {} not found", imei))?;
        Ok(device.clone())
    }
    async fn get_device_commands(&self, imei: String) -> Result<Vec<Command>> {
        Ok(Vec::new())
    }
    async fn remove_device_command(&self, imei: String) -> Result<()> {
        Ok(())
    }
    async fn update_device_listener_info(&self, imei: String, listener_name: String) -> Result<()> {
        Ok(())
    }
    async fn close(&mut self) -> Result<()> {
        self.registered_devices.write().await.clear();
        Ok(())
    }
}
