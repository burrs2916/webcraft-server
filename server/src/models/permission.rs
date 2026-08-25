//! 权限模型

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 权限类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PermissionType {
    /// API 接口权限
    Api,
    /// 菜单权限
    Menu,
    /// 按钮权限
    Button,
}

impl PermissionType {
    pub fn as_str(&self) -> &'static str {
        match self {
            PermissionType::Api => "api",
            PermissionType::Menu => "menu",
            PermissionType::Button => "button",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "menu" => PermissionType::Menu,
            "button" => PermissionType::Button,
            _ => PermissionType::Api,
        }
    }
}

/// 权限状态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum PermissionStatus {
    /// 活跃
    Active,
    /// 已禁用
    Disabled,
}

impl PermissionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            PermissionStatus::Active => "active",
            PermissionStatus::Disabled => "disabled",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "disabled" => PermissionStatus::Disabled,
            _ => PermissionStatus::Active,
        }
    }
}

/// 权限实体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Permission {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub description: Option<String>,
    pub type_: PermissionType,
    pub parent_id: Option<Uuid>,
    pub sort_order: i32,
    pub status: PermissionStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

impl Permission {
    pub fn from_row(row: &tokio_postgres::Row) -> Self {
        let type_str: String = row.get("type");
        let status_str: String = row.get("status");
        Self {
            id: row.get("id"),
            name: row.get("name"),
            code: row.get("code"),
            description: row.get("description"),
            type_: PermissionType::from_str(&type_str),
            parent_id: row.get("parent_id"),
            sort_order: row.get("sort_order"),
            status: PermissionStatus::from_str(&status_str),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
            deleted_at: row.get("deleted_at"),
        }
    }

    pub fn is_active(&self) -> bool {
        self.status == PermissionStatus::Active && self.deleted_at.is_none()
    }
}

/// 创建权限请求
#[derive(Debug, Deserialize)]
pub struct CreatePermissionRequest {
    pub name: String,
    pub code: String,
    pub description: Option<String>,
    pub type_: Option<String>,
    pub parent_id: Option<Uuid>,
    pub sort_order: Option<i32>,
}

/// 更新权限请求
#[derive(Debug, Deserialize)]
pub struct UpdatePermissionRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub parent_id: Option<Uuid>,
    pub sort_order: Option<i32>,
    pub status: Option<String>,
}

/// 分配权限给角色请求
#[derive(Debug, Deserialize)]
pub struct AssignPermissionsRequest {
    pub permission_ids: Vec<Uuid>,
}
