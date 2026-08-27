//! Redis 连接池

use redis::aio::ConnectionManager;
use redis::Client;
use std::sync::Arc;
use tokio::sync::OnceCell;
use tracing::{info, warn};

use crate::config::RedisConfig;

/// Redis 连接池
///
/// 连接惰性建立：Redis 暂不可用时池仍可创建（服务照常启动，不因 Redis
/// 缺失而退出），首次实际操作时才建连；失败后下次调用自动重试，
/// 成功后由 ConnectionManager 负责断线重连。
#[derive(Clone)]
pub struct RedisPool {
    client: Client,
    manager: Arc<OnceCell<ConnectionManager>>,
}

impl RedisPool {
    /// 创建 Redis 连接池
    ///
    /// 仅解析 URL 并预热连接；预热失败只告警不报错。
    /// 返回 Err 仅在 URL 非法等配置错误时发生。
    pub async fn new(config: &RedisConfig) -> anyhow::Result<Self> {
        let client = Client::open(config.url.as_str())?;
        let pool = Self {
            client: client.clone(),
            manager: Arc::new(OnceCell::new()),
        };
        if pool.get_manager().await.is_ok() {
            info!(
                "Redis 连接池已创建 (max_connections={})",
                config.max_connections
            );
        }
        Ok(pool)
    }

    /// 获取底层连接管理器（惰性建连 + 失败自动重试）
    async fn get_manager(&self) -> anyhow::Result<ConnectionManager> {
        let manager = self
            .manager
            .get_or_try_init(|| async { ConnectionManager::new(self.client.clone()).await })
            .await?;
        Ok(manager.clone())
    }

    /// 测试连接是否可用
    pub async fn ping(&self) -> bool {
        match self.get_manager().await {
            Ok(mut conn) => {
                matches!(
                    redis::cmd("PING").query_async::<String>(&mut conn).await,
                    Ok(v) if v == "PONG"
                )
            }
            Err(e) => {
                warn!("Redis ping 失败: {}", e);
                false
            }
        }
    }

    /// 设置字符串值
    pub async fn set(&self, key: &str, value: &str) -> anyhow::Result<()> {
        use redis::AsyncCommands;
        let mut conn = self.get_manager().await?;
        conn.set::<_, _, ()>(key, value).await?;
        Ok(())
    }

    /// 设置字符串值 + 过期时间（秒）
    pub async fn set_ex(&self, key: &str, value: &str, seconds: u64) -> anyhow::Result<()> {
        use redis::AsyncCommands;
        let mut conn = self.get_manager().await?;
        conn.set_ex::<_, _, ()>(key, value, seconds).await?;
        Ok(())
    }

    /// 获取字符串值
    pub async fn get(&self, key: &str) -> anyhow::Result<Option<String>> {
        use redis::AsyncCommands;
        let mut conn = self.get_manager().await?;
        let val: Option<String> = conn.get(key).await?;
        Ok(val)
    }

    /// 删除 key
    pub async fn del(&self, key: &str) -> anyhow::Result<()> {
        use redis::AsyncCommands;
        let mut conn = self.get_manager().await?;
        conn.del::<_, ()>(key).await?;
        Ok(())
    }

    /// 检查 key 是否存在
    pub async fn exists(&self, key: &str) -> anyhow::Result<bool> {
        use redis::AsyncCommands;
        let mut conn = self.get_manager().await?;
        let val: bool = conn.exists(key).await?;
        Ok(val)
    }

    /// 设置 key 过期时间（秒）
    pub async fn expire(&self, key: &str, seconds: u64) -> anyhow::Result<()> {
        use redis::AsyncCommands;
        let mut conn = self.get_manager().await?;
        conn.expire::<_, ()>(key, seconds as i64).await?;
        Ok(())
    }

    /// ZSET - 添加元素
    pub async fn zadd(&self, key: &str, member: &str, score: f64) -> anyhow::Result<()> {
        use redis::AsyncCommands;
        let mut conn = self.get_manager().await?;
        conn.zadd::<_, _, _, ()>(key, member, score).await?;
        Ok(())
    }

    /// ZSET - 获取元素数量
    pub async fn zcard(&self, key: &str) -> anyhow::Result<u64> {
        use redis::AsyncCommands;
        let mut conn = self.get_manager().await?;
        let count: u64 = conn.zcard(key).await?;
        Ok(count)
    }

    /// ZSET - 按分数范围移除元素
    pub async fn zremrangebyscore(&self, key: &str, min: f64, max: f64) -> anyhow::Result<u64> {
        use redis::AsyncCommands;
        let mut conn = self.get_manager().await?;
        let count: u64 = conn.zrembyscore(key, min, max).await?;
        Ok(count)
    }
}
