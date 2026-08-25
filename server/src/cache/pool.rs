//! Redis 连接池

use redis::aio::ConnectionManager;
use redis::Client;
use tracing::{info, warn};

use crate::config::RedisConfig;

/// Redis 连接池
#[derive(Clone)]
pub struct RedisPool {
    client: Client,
    /// 异步连接管理器（内部连接池）
    manager: ConnectionManager,
}

impl RedisPool {
    /// 创建 Redis 连接池
    pub async fn new(config: &RedisConfig) -> anyhow::Result<Self> {
        let client = Client::open(config.url.as_str())?;
        let manager = ConnectionManager::new(client.clone()).await?;

        info!(
            "Redis 连接池已创建 (max_connections={})",
            config.max_connections
        );

        Ok(Self { client, manager })
    }

    /// 获取连接管理器（用于异步操作）
    pub fn conn(&self) -> ConnectionManager {
        self.manager.clone()
    }

    /// 测试连接是否可用
    pub async fn ping(&self) -> bool {
        let mut conn = self.manager.clone();
        match redis::cmd("PING").query_async::<String>(&mut conn).await {
            Ok(v) => v == "PONG",
            Err(e) => {
                warn!("Redis ping 失败: {}", e);
                false
            }
        }
    }

    /// 设置字符串值
    pub async fn set(&self, key: &str, value: &str) -> anyhow::Result<()> {
        use redis::AsyncCommands;
        let mut conn = self.manager.clone();
        conn.set::<_, _, ()>(key, value).await?;
        Ok(())
    }

    /// 设置字符串值 + 过期时间（秒）
    pub async fn set_ex(&self, key: &str, value: &str, seconds: u64) -> anyhow::Result<()> {
        use redis::AsyncCommands;
        let mut conn = self.manager.clone();
        conn.set_ex::<_, _, ()>(key, value, seconds).await?;
        Ok(())
    }

    /// 获取字符串值
    pub async fn get(&self, key: &str) -> anyhow::Result<Option<String>> {
        use redis::AsyncCommands;
        let mut conn = self.manager.clone();
        let val: Option<String> = conn.get(key).await?;
        Ok(val)
    }

    /// 删除 key
    pub async fn del(&self, key: &str) -> anyhow::Result<()> {
        use redis::AsyncCommands;
        let mut conn = self.manager.clone();
        conn.del::<_, ()>(key).await?;
        Ok(())
    }

    /// 检查 key 是否存在
    pub async fn exists(&self, key: &str) -> anyhow::Result<bool> {
        use redis::AsyncCommands;
        let mut conn = self.manager.clone();
        let val: bool = conn.exists(key).await?;
        Ok(val)
    }

    /// 设置 key 过期时间（秒）
    pub async fn expire(&self, key: &str, seconds: u64) -> anyhow::Result<()> {
        use redis::AsyncCommands;
        let mut conn = self.manager.clone();
        conn.expire::<_, ()>(key, seconds as i64).await?;
        Ok(())
    }

    /// ZSET - 添加元素
    pub async fn zadd(&self, key: &str, member: &str, score: f64) -> anyhow::Result<()> {
        use redis::AsyncCommands;
        let mut conn = self.manager.clone();
        conn.zadd::<_, _, _, ()>(key, member, score).await?;
        Ok(())
    }

    /// ZSET - 获取元素数量
    pub async fn zcard(&self, key: &str) -> anyhow::Result<u64> {
        use redis::AsyncCommands;
        let mut conn = self.manager.clone();
        let count: u64 = conn.zcard(key).await?;
        Ok(count)
    }

    /// ZSET - 按分数范围移除元素
    pub async fn zremrangebyscore(&self, key: &str, min: f64, max: f64) -> anyhow::Result<u64> {
        use redis::AsyncCommands;
        let mut conn = self.manager.clone();
        let count: u64 = conn.zrembyscore(key, min, max).await?;
        Ok(count)
    }
}
