//! 插件模型

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 插件实体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginEntity {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub version: String,
    pub description: Option<String>,
    pub author: Option<String>,
    pub icon: Option<String>,
    pub enabled: bool,
    pub settings: serde_json::Value,
    pub sort_order: i32,
    pub status: String,
    pub installed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

impl PluginEntity {
    pub fn from_row(row: &tokio_postgres::Row) -> Self {
        Self {
            id: row.get("id"),
            code: row.get("code"),
            name: row.get("name"),
            version: row.get("version"),
            description: row.get("description"),
            author: row.get("author"),
            icon: row.get("icon"),
            enabled: row.get("enabled"),
            settings: row.get("settings"),
            sort_order: row.get("sort_order"),
            status: row.get("status"),
            installed_at: row.get("installed_at"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
            deleted_at: row.get("deleted_at"),
        }
    }

    pub fn is_active(&self) -> bool {
        self.status == "active" && self.deleted_at.is_none()
    }
}

/// 插件状态
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PluginStatus {
    Active,
    Disabled,
}

impl PluginStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PluginStatus::Active => "active",
            PluginStatus::Disabled => "disabled",
        }
    }
}

/// 更新插件配置请求
#[derive(Debug, Deserialize)]
pub struct UpdatePluginConfigRequest {
    pub enabled: Option<bool>,
    pub settings: Option<serde_json::Value>,
}
