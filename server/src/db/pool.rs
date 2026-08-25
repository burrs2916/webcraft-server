//! 数据库连接池
//!
//! 使用 bb8 + tokio-postgres 提供异步连接池。

use bb8::Pool;
use bb8_postgres::PostgresConnectionManager;
use std::time::Duration;
use tokio_postgres::NoTls;

use crate::config::DatabaseConfig;

/// 数据库连接池
#[derive(Clone)]
pub struct DbPool {
    pub inner: Pool<PostgresConnectionManager<NoTls>>,
}

impl DbPool {
    /// 创建连接池
    pub async fn new(config: &DatabaseConfig) -> anyhow::Result<Self> {
        let manager = PostgresConnectionManager::new_from_stringlike(&config.url, NoTls)?;

        let pool = Pool::builder()
            .max_size(config.max_connections)
            .min_idle(Some(config.min_connections))
            .idle_timeout(Some(Duration::from_secs(300)))
            .max_lifetime(Some(Duration::from_secs(1800)))
            .connection_timeout(Duration::from_secs(config.connect_timeout_secs))
            .build(manager)
            .await?;

        Ok(Self { inner: pool })
    }

    /// 测试连接是否可用
    pub async fn ping(&self) -> anyhow::Result<()> {
        let conn = self.inner.get().await?;
        conn.simple_query("SELECT 1").await?;
        Ok(())
    }

    /// 获取内部池引用
    pub fn get(&self) -> &Pool<PostgresConnectionManager<NoTls>> {
        &self.inner
    }
}
