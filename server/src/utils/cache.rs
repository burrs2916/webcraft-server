//! 响应缓存工具
//!
//! 提供基于 Redis 的通用缓存工具，供业务代码按需使用。
//!
//! 相比全局缓存中间件，这种方式更灵活，可以精确控制缓存粒度。

use tracing::{debug, warn};

use crate::cache::RedisPool;

/// 缓存工具
pub struct CacheUtil;

impl CacheUtil {
    /// 获取缓存值
    pub async fn get<T: serde::de::DeserializeOwned>(
        redis: &crate::cache::RedisPool,
        key: &str,
    ) -> Option<T> {
        match redis.get(key).await {
            Ok(Some(val)) => match serde_json::from_str::<T>(&val) {
                Ok(v) => {
                    debug!("缓存命中: {}", key);
                    Some(v)
                }
                Err(e) => {
                    warn!("缓存反序列化失败: {} - {}", key, e);
                    None
                }
            },
            Ok(None) => None,
            Err(e) => {
                warn!("读取缓存失败: {} - {}", key, e);
                None
            }
        }
    }

    /// 设置缓存值
    pub async fn set<T: serde::Serialize>(
        redis: &RedisPool,
        key: &str,
        value: &T,
        ttl: u64,
    ) {
        match serde_json::to_string(value) {
            Ok(json_str) => {
                if let Err(e) = redis.set(key, &json_str).await {
                    warn!("写入缓存失败: {} - {}", key, e);
                    return;
                }
                if ttl > 0 {
                    if let Err(e) = redis.expire(key, ttl).await {
                        warn!("设置缓存过期失败: {} - {}", key, e);
                    }
                }
            }
            Err(e) => {
                warn!("缓存序列化失败: {} - {}", key, e);
            }
        }
    }

    /// 删除缓存
    pub async fn delete(redis: &RedisPool, key: &str) {
        if let Err(e) = redis.del(key).await {
            warn!("删除缓存失败: {} - {}", key, e);
        }
    }

    /// 生成缓存 key
    pub fn key(prefix: &str, parts: &[&str]) -> String {
        format!("{}:{}", prefix, parts.join(":"))
    }
}

/// 缓存 key 前缀常量
pub mod cache_keys {
    /// 用户权限缓存前缀
    pub const USER_PERMISSIONS: &str = "cache:user_perms";
    /// 数据模型缓存前缀
    pub const DATA_MODEL: &str = "cache:data_model";
    /// 角色权限缓存前缀
    pub const ROLE_PERMISSIONS: &str = "cache:role_perms";
    /// 字典/配置缓存前缀
    pub const DICT: &str = "cache:dict";
}
