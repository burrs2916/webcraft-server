//! 数据模型

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// 字段类型
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum FieldType {
    String,
    Text,
    Integer,
    Float,
    Boolean,
    Date,
    DateTime,
    Json,
    Uuid,
}

impl FieldType {
    pub fn as_str(&self) -> &'static str {
        match self {
            FieldType::String => "string",
            FieldType::Text => "text",
            FieldType::Integer => "integer",
            FieldType::Float => "float",
            FieldType::Boolean => "boolean",
            FieldType::Date => "date",
            FieldType::DateTime => "datetime",
            FieldType::Json => "json",
            FieldType::Uuid => "uuid",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "text" => FieldType::Text,
            "integer" => FieldType::Integer,
            "float" => FieldType::Float,
            "boolean" => FieldType::Boolean,
            "date" => FieldType::Date,
            "datetime" => FieldType::DateTime,
            "json" => FieldType::Json,
            "uuid" => FieldType::Uuid,
            _ => FieldType::String,
        }
    }

    /// 对应的 PostgreSQL 列类型
    pub fn pg_type(&self) -> &'static str {
        match self {
            FieldType::String => "VARCHAR(255)",
            FieldType::Text => "TEXT",
            FieldType::Integer => "INTEGER",
            FieldType::Float => "NUMERIC(20,6)",
            FieldType::Boolean => "BOOLEAN",
            FieldType::Date => "DATE",
            FieldType::DateTime => "TIMESTAMPTZ",
            FieldType::Json => "JSONB",
            FieldType::Uuid => "UUID",
        }
    }
}

/// 数据模型实体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataModel {
    pub id: Uuid,
    pub name: String,
    pub code: String,
    pub table_name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub sort_order: i32,
    pub status: String,
    pub enable_list: bool,
    pub enable_create: bool,
    pub enable_read: bool,
    pub enable_update: bool,
    pub enable_delete: bool,
    pub enable_export: bool,
    pub soft_delete: bool,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

impl DataModel {
    pub fn from_row(row: &tokio_postgres::Row) -> Self {
        Self {
            id: row.get("id"),
            name: row.get("name"),
            code: row.get("code"),
            table_name: row.get("table_name"),
            description: row.get("description"),
            icon: row.get("icon"),
            sort_order: row.get("sort_order"),
            status: row.get("status"),
            enable_list: row.get("enable_list"),
            enable_create: row.get("enable_create"),
            enable_read: row.get("enable_read"),
            enable_update: row.get("enable_update"),
            enable_delete: row.get("enable_delete"),
            enable_export: row.get("enable_export"),
            soft_delete: row.get("soft_delete"),
            created_by: row.get("created_by"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
            deleted_at: row.get("deleted_at"),
        }
    }

    pub fn is_active(&self) -> bool {
        self.status == "active" && self.deleted_at.is_none()
    }
}

/// 数据模型字段实体
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DataModelField {
    pub id: Uuid,
    pub model_id: Uuid,
    pub name: String,
    pub code: String,
    pub field_type: FieldType,
    pub column_name: String,
    pub label: Option<String>,
    pub description: Option<String>,
    pub default_value: Option<String>,
    pub placeholder: Option<String>,
    pub sort_order: i32,
    pub required: bool,
    pub unique_field: bool,
    pub searchable: bool,
    pub sortable: bool,
    pub list_show: bool,
    pub form_show: bool,
    pub read_only: bool,
    pub min_length: Option<i32>,
    pub max_length: Option<i32>,
    pub options: Option<serde_json::Value>,
    pub validation: Option<serde_json::Value>,
    pub component_type: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

impl DataModelField {
    pub fn from_row(row: &tokio_postgres::Row) -> Self {
        let field_type_str: String = row.get("field_type");
        Self {
            id: row.get("id"),
            model_id: row.get("model_id"),
            name: row.get("name"),
            code: row.get("code"),
            field_type: FieldType::from_str(&field_type_str),
            column_name: row.get("column_name"),
            label: row.get("label"),
            description: row.get("description"),
            default_value: row.get("default_value"),
            placeholder: row.get("placeholder"),
            sort_order: row.get("sort_order"),
            required: row.get("required"),
            unique_field: row.get("unique_field"),
            searchable: row.get("searchable"),
            sortable: row.get("sortable"),
            list_show: row.get("list_show"),
            form_show: row.get("form_show"),
            read_only: row.get("read_only"),
            min_length: row.get("min_length"),
            max_length: row.get("max_length"),
            options: row.get("options"),
            validation: row.get("validation"),
            component_type: row.get("component_type"),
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

/// 创建数据模型请求
#[derive(Debug, Deserialize)]
pub struct CreateDataModelRequest {
    pub name: String,
    pub code: String,
    pub table_name: String,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub sort_order: Option<i32>,
    pub soft_delete: Option<bool>,
}

/// 更新数据模型请求
#[derive(Debug, Deserialize)]
pub struct UpdateDataModelRequest {
    pub name: Option<String>,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub sort_order: Option<i32>,
    pub status: Option<String>,
    pub enable_list: Option<bool>,
    pub enable_create: Option<bool>,
    pub enable_read: Option<bool>,
    pub enable_update: Option<bool>,
    pub enable_delete: Option<bool>,
    pub enable_export: Option<bool>,
}

/// 创建字段请求
#[derive(Debug, Deserialize)]
pub struct CreateFieldRequest {
    pub name: String,
    pub code: String,
    pub field_type: String,
    pub column_name: String,
    pub label: Option<String>,
    pub description: Option<String>,
    pub default_value: Option<String>,
    pub placeholder: Option<String>,
    pub sort_order: Option<i32>,
    pub required: Option<bool>,
    pub unique_field: Option<bool>,
    pub searchable: Option<bool>,
    pub sortable: Option<bool>,
    pub list_show: Option<bool>,
    pub form_show: Option<bool>,
    pub read_only: Option<bool>,
    pub min_length: Option<i32>,
    pub max_length: Option<i32>,
    pub options: Option<serde_json::Value>,
    pub validation: Option<serde_json::Value>,
    pub component_type: Option<String>,
}

/// 更新字段请求
#[derive(Debug, Deserialize)]
pub struct UpdateFieldRequest {
    pub name: Option<String>,
    pub label: Option<String>,
    pub description: Option<String>,
    pub default_value: Option<String>,
    pub placeholder: Option<String>,
    pub sort_order: Option<i32>,
    pub required: Option<bool>,
    pub searchable: Option<bool>,
    pub sortable: Option<bool>,
    pub list_show: Option<bool>,
    pub form_show: Option<bool>,
    pub read_only: Option<bool>,
    pub min_length: Option<i32>,
    pub max_length: Option<i32>,
    pub options: Option<serde_json::Value>,
    pub validation: Option<serde_json::Value>,
    pub component_type: Option<String>,
    pub status: Option<String>,
}
