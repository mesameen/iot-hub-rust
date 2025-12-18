use std::{collections::HashMap, time::Duration};

use anyhow::{Result, anyhow};
use fred::{bytes_utils::Str, cmd, prelude::*};
use tonic::async_trait;
use tracing::{error, info};

use crate::{
    cache::CacheRepo,
    config::{self},
    iot::common::v1::{Command, RegisteredDevice},
};

#[derive(Debug)]
pub struct RedisCache {
    pool: Pool,
}

impl RedisCache {
    pub async fn new() -> Result<RedisCache> {
        let conf = config::get_config();
        let redis_conf = Config::from_url(&conf.redis.address)?;
        let pool = Builder::from_config(redis_conf)
            .with_connection_config(|config| config.connection_timeout = Duration::from_secs(10))
            .set_policy(ReconnectPolicy::new_exponential(0, 300, 30_000, 2))
            .build_pool(5)
            .expect("Failed to create redis pool");
        pool.init().await.expect("Failed to connect to redis");
        info!("Successfully connected to Redis");
        Ok(Self { pool })
    }
}

#[async_trait]
impl CacheRepo for RedisCache {
    async fn authenticate_device(&self, imei: &str) -> Result<RegisteredDevice> {
        let conf = config::get_config();
        // TODO: Handle the error for now, sending success response
        if conf.common.is_auth_enabled {
            let auth_res: Option<String> =
                match self.pool.hget(&conf.redis.registered_devices, imei).await {
                    Ok(res) => res,
                    Err(e) => {
                        error!(
                            "Failed to get registerd device for {imei} from redis. Error: {}",
                            e
                        );
                        return Err(anyhow!(
                            "Failed to get registerd device for {} from redis. Error: {}",
                            imei,
                            e
                        ));
                    }
                };
            let device_json = match auth_res {
                Some(res) => res,
                None => {
                    error!("Device not registered for IMEI: {}", imei);
                    return Err(anyhow!("Device not registed for IMEI {}", imei));
                }
            };
            let device: RegisteredDevice = match serde_json::from_str(&device_json) {
                Ok(dev) => dev,
                Err(e) => {
                    error!(
                        "Failed to unmarshal registered device for {}. Error: {}",
                        imei, e
                    );
                    return Err(anyhow!(
                        "Failed to unmarshal registered device for {}. Error: {}",
                        imei,
                        e
                    ));
                }
            };
            info!("Auth device fetched from redis: {}", device.imei);
            Ok(device)
        } else {
            Ok(RegisteredDevice {
                imei: imei.to_string(),
                tenant_group_id: "1".to_string(),
                device_type_id: 1,
                parser_id: 1,
                ..Default::default()
            })
        }
    }
    async fn get_device_commands(&self, imei: String) -> Result<Vec<Command>> {
        let conf = config::get_config();
        let commands_hash = format!("{}-{}", &conf.redis.pending_commands_prefix, imei);
        let commands_res: HashMap<String, String> =
            match self.pool.hgetall(commands_hash.clone()).await {
                Ok(res) => res,
                Err(e) => {
                    error!(
                        "Failed to get pending commands from redis for hash {}. Error: {}",
                        commands_hash, e
                    );
                    HashMap::new()
                }
            };
        let mut commands = Vec::new();
        for (k, v) in commands_res {
            match serde_json::from_str::<Command>(&v) {
                Ok(cmd) => commands.push(cmd),
                Err(e) => error!("Failed to unmarshal command for key {}: {}", k, e),
            }
        }
        info!("No of commands retrieved from redis: {}", commands.len());
        Ok(commands)
    }
    async fn remove_device_command(&self, imei: String) -> Result<()> {
        Ok(())
    }
    async fn update_device_listener_info(&self, imei: String, pod_name: String) -> Result<()> {
        let conf = config::get_config();
        self.pool
            .hset::<(), _, _>(&conf.redis.device_listener_map, (imei, pod_name))
            .await?;
        // self.pool
        //     .hset::<(), _, _>(
        //         &conf.redis.devices_last_activity_hash,
        //         (device_id.clone(), payload),
        //     )
        //     .await
        //     .map_err(|e| {
        //         anyhow::anyhow!(
        //             "Updating device's {} last activity failed. Error: {}",
        //             device_id,
        //             e
        //         )
        //     })?;

        //     self.pool.hset(key, values)
        //     .await
        //     .map_err(|e| {})
        Ok(())
    }
    async fn close(&mut self) -> Result<()> {
        Ok(())
    }
}
