//! 文件模型

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 文件实体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntity {
    pub id: Uuid,
    pub name: String,
    pub storage_name: String,
    pub path: String,
    pub size: i64,
    pub mime_type: Option<String>,
    pub extension: Option<String>,
    pub md5: Option<String>,
    pub storage_type: String,
    pub url: Option<String>,
    pub uploader_id: Option<Uuid>,
    pub uploader_name: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

impl FileEntity {
    pub fn from_row(row: &tokio_postgres::Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get("name"),
            storage_name: row.get("storage_name"),
            path: row.get("path"),
            size: row.get("size"),
            mime_type: row.get("mime_type"),
            extension: row.get("extension"),
            md5: row.get("md5"),
            storage_type: row.get("storage_type"),
            url: row.get("url"),
            uploader_id: row.get("uploader_id"),
            uploader_name: row.get("uploader_name"),
            status: row.get("status"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
            deleted_at: row.get("deleted_at"),
        }
    }

    pub fn is_active(&self) -> bool {
        self.status == "active" && self.deleted_at.is_none()
    }
}

/// 文件上传响应
#[derive(Debug, Serialize)]
pub struct FileUploadResponse {
    pub id: Uuid,
    pub name: String,
    pub url: String,
    pub size: i64,
    pub mime_type: Option<String>,
}

/// 文件查询参数
#[derive(Debug, Deserialize)]
pub struct FileQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub keyword: Option<String>,
    pub uploader_id: Option<Uuid>,
    pub storage_type: Option<String>,
}
