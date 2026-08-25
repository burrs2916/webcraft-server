//! 动态路由引擎
//!
//! 从数据库加载路由配置，构建 axum Router。

use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

pub mod loader;

pub use loader::RouteLoader;

/// 路由配置（从数据库读取）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RouteConfig {
    pub id: i64,
    pub path: String,
    pub method: String,
    pub handler: String,
    pub auth_required: bool,
    pub permission_key: Option<String>,
    pub rate_limit: Option<String>,
    pub cache_ttl: Option<i32>,
    pub enabled: bool,
    pub sort_order: i32,
    pub config_json: Option<serde_json::Value>,
}

impl RouteConfig {
    /// 从数据库行转换
    pub fn from_row(row: &Row) -> Self {
        Self {
            id: row.get::<_, i64>("id"),
            path: row.get::<_, String>("path"),
            method: row.get::<_, String>("method"),
            handler: row.get::<_, String>("handler"),
            auth_required: row.get::<_, bool>("auth_required"),
            permission_key: row.get::<_, Option<String>>("permission_key"),
            rate_limit: row.get::<_, Option<String>>("rate_limit"),
            cache_ttl: row.get::<_, Option<i32>>("cache_ttl"),
            enabled: row.get::<_, bool>("enabled"),
            sort_order: row.get::<_, i32>("sort_order"),
            config_json: row
                .get::<_, Option<serde_json::Value>>("config_json"),
        }
    }
}
