//! 数据模型引擎
//!
//! 核心通用 CRUD 引擎，根据数据模型配置动态生成 SQL 并执行操作。

use serde_json::Value;
use tokio_postgres::Row;
use tracing::{debug, info};
use uuid::Uuid;

use crate::db::DbPool;
use crate::models::data_model::{DataModel, DataModelField, FieldType};
use crate::repositories::data_model_repo::DataModelRepository;

/// 数据模型引擎
pub struct DataModelEngine;

impl DataModelEngine {
    /// 创建模型对应的数据库表
    pub async fn create_table(
        pool: &DbPool,
        model: &DataModel,
        fields: &[DataModelField],
    ) -> anyhow::Result<()> {
        let table_name = &model.table_name;

        // 验证表名安全（只允许字母、数字、下划线）
        if !table_name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(anyhow::anyhow!("无效的表名: {}", table_name));
        }

        let mut columns: Vec<String> = Vec::new();

        // 主键
        columns.push("id UUID PRIMARY KEY DEFAULT gen_random_uuid()".to_string());

        // 业务字段
        for field in fields {
            let col = format!(
                "{} {} {}",
                field.column_name,
                field.field_type.pg_type(),
                if field.required { "NOT NULL" } else { "" }
            );
            columns.push(col);
        }

        // 系统字段
        if model.soft_delete {
            columns.push("created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()".to_string());
            columns.push("updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()".to_string());
            columns.push("deleted_at TIMESTAMPTZ".to_string());
        } else {
            columns.push("created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()".to_string());
            columns.push("updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()".to_string());
        }

        let sql = format!(
            "CREATE TABLE IF NOT EXISTS {} ({})",
            table_name,
            columns.join(", ")
        );

        debug!("创建表 SQL: {}", sql);

        let conn = pool.get().get().await?;
        conn.execute(&sql, &[]).await?;

        // 创建索引
        for field in fields {
            if field.unique_field {
                let idx_sql = format!(
                    "CREATE UNIQUE INDEX IF NOT EXISTS idx_{}_{}_unique ON {} ({})",
                    table_name, field.column_name, table_name, field.column_name
                );
                conn.execute(&idx_sql, &[]).await?;
            }
            if field.searchable {
                let idx_sql = format!(
                    "CREATE INDEX IF NOT EXISTS idx_{}_{} ON {} ({})",
                    table_name, field.column_name, table_name, field.column_name
                );
                conn.execute(&idx_sql, &[]).await?;
            }
        }

        info!("数据表创建成功: {}", table_name);
        Ok(())
    }

    /// 通用列表查询
    pub async fn list(
        pool: &DbPool,
        model: &DataModel,
        fields: &[DataModelField],
        page: u64,
        page_size: u64,
        keyword: Option<&str>,
        sort_by: Option<&str>,
        sort_order: Option<&str>,
    ) -> anyhow::Result<(Vec<Value>, u64)> {
        let table_name = &model.table_name;
        let active_fields: Vec<&DataModelField> = fields.iter().filter(|f| f.is_active()).collect();

        // 构建 SELECT 列
        let select_cols = Self::build_select_columns(&active_fields);

        // 构建 WHERE 条件
        let where_clause = Self::build_where_clause(&active_fields, keyword, model.soft_delete);

        // 构建 ORDER BY
        let order_by = Self::build_order_by(&active_fields, sort_by, sort_order);

        // 分页
        let offset = (page.saturating_sub(1)) * page_size;

        // 查询总数
        let count_sql = format!("SELECT COUNT(*) FROM {} WHERE {}", table_name, where_clause);

        let conn = pool.get().get().await?;
        let count_row = conn.query_one(&count_sql, &[]).await?;
        let total: i64 = count_row.get(0);

        // 查询数据
        let data_sql = format!(
            "SELECT {} FROM {} WHERE {} {} LIMIT {} OFFSET {}",
            select_cols, table_name, where_clause, order_by, page_size, offset
        );

        let rows = conn.query(&data_sql, &[]).await?;

        let items: Vec<Value> = rows
            .iter()
            .map(|row| Self::row_to_json(row, &active_fields))
            .collect();

        Ok((items, total as u64))
    }

    /// 通用详情查询
    pub async fn get_by_id(
        pool: &DbPool,
        model: &DataModel,
        fields: &[DataModelField],
        id: Uuid,
    ) -> anyhow::Result<Option<Value>> {
        let table_name = &model.table_name;
        let active_fields: Vec<&DataModelField> = fields.iter().filter(|f| f.is_active()).collect();
        let select_cols = Self::build_select_columns(&active_fields);

        let where_clause = Self::build_where_clause(&active_fields, None, model.soft_delete);
        let sql = format!(
            "SELECT {} FROM {} WHERE {} AND id = $1 LIMIT 1",
            select_cols, table_name, where_clause
        );

        let conn = pool.get().get().await?;
        let rows = conn.query(&sql, &[&id]).await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Self::row_to_json(&rows[0], &active_fields)))
        }
    }

    /// 通用创建
    pub async fn create(
        pool: &DbPool,
        model: &DataModel,
        fields: &[DataModelField],
        data: &Value,
    ) -> anyhow::Result<Value> {
        let table_name = &model.table_name;
        let active_fields: Vec<&DataModelField> = fields
            .iter()
            .filter(|f| f.is_active() && !f.read_only)
            .collect();

        let mut columns = Vec::new();
        let mut placeholders = Vec::new();
        let mut values: Vec<Box<dyn tokio_postgres::types::ToSql + Sync + Send>> = Vec::new();
        let mut idx = 1;

        for field in &active_fields {
            if let Some(val) = data.get(&field.code) {
                columns.push(field.column_name.clone());
                placeholders.push(format!("${}", idx));
                values.push(Self::json_to_sql_value(val, &field.field_type));
                idx += 1;
            } else if field.required && field.default_value.is_none() {
                return Err(anyhow::anyhow!("缺少必填字段: {}", field.name));
            }
        }

        if columns.is_empty() {
            return Err(anyhow::anyhow!("没有有效的字段数据"));
        }

        let active_fields_for_select: Vec<&DataModelField> =
            fields.iter().filter(|f| f.is_active()).collect();
        let select_cols = Self::build_select_columns(&active_fields_for_select);

        let sql = format!(
            "INSERT INTO {} ({}) VALUES ({}) RETURNING {}",
            table_name,
            columns.join(", "),
            placeholders.join(", "),
            select_cols
        );

        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                &sql,
                &values
                    .iter()
                    .map(|v| v.as_ref() as &(dyn tokio_postgres::types::ToSql + Sync))
                    .collect::<Vec<_>>(),
            )
            .await?;

        let result = Self::row_to_json(&row, &active_fields_for_select);
        info!(
            "创建记录成功: {} -> {}",
            table_name,
            result.get("id").and_then(|v| v.as_str()).unwrap_or("")
        );

        Ok(result)
    }

    /// 通用更新
    pub async fn update(
        pool: &DbPool,
        model: &DataModel,
        fields: &[DataModelField],
        id: Uuid,
        data: &Value,
    ) -> anyhow::Result<Option<Value>> {
        let table_name = &model.table_name;
        let active_fields: Vec<&DataModelField> = fields
            .iter()
            .filter(|f| f.is_active() && !f.read_only)
            .collect();

        let mut sets = Vec::new();
        let mut values: Vec<Box<dyn tokio_postgres::types::ToSql + Sync + Send>> = Vec::new();
        let mut idx = 1;

        for field in &active_fields {
            if let Some(val) = data.get(&field.code) {
                sets.push(format!("{} = ${}", field.column_name, idx));
                values.push(Self::json_to_sql_value(val, &field.field_type));
                idx += 1;
            }
        }

        if sets.is_empty() {
            // 没有要更新的字段，直接返回当前记录
            return Self::get_by_id(pool, model, fields, id).await;
        }

        // 添加 updated_at
        sets.push("updated_at = NOW()".to_string());

        let active_fields_for_select: Vec<&DataModelField> =
            fields.iter().filter(|f| f.is_active()).collect();
        let select_cols = Self::build_select_columns(&active_fields_for_select);

        let where_cond = if model.soft_delete {
            "deleted_at IS NULL"
        } else {
            "1=1"
        };

        let sql = format!(
            "UPDATE {} SET {} WHERE id = ${} AND {} RETURNING {}",
            table_name,
            sets.join(", "),
            idx,
            where_cond,
            select_cols
        );

        values.push(Box::new(id));

        let conn = pool.get().get().await?;
        let result = conn
            .query_opt(
                &sql,
                &values
                    .iter()
                    .map(|v| v.as_ref() as &(dyn tokio_postgres::types::ToSql + Sync))
                    .collect::<Vec<_>>(),
            )
            .await?;

        match result {
            Some(row) => {
                info!("更新记录成功: {} -> {}", table_name, id);
                Ok(Some(Self::row_to_json(&row, &active_fields_for_select)))
            }
            None => Ok(None),
        }
    }

    /// 通用删除
    pub async fn delete(pool: &DbPool, model: &DataModel, id: Uuid) -> anyhow::Result<bool> {
        let table_name = &model.table_name;

        let sql = if model.soft_delete {
            format!(
                "UPDATE {} SET deleted_at = NOW(), updated_at = NOW() WHERE id = $1 AND deleted_at IS NULL",
                table_name
            )
        } else {
            format!("DELETE FROM {} WHERE id = $1", table_name)
        };

        let conn = pool.get().get().await?;
        let result = conn.execute(&sql, &[&id]).await?;

        if result > 0 {
            info!("删除记录成功: {} -> {}", table_name, id);
        }

        Ok(result > 0)
    }

    // ==================== 辅助方法 ====================

    /// 构建 SELECT 列
    fn build_select_columns(fields: &[&DataModelField]) -> String {
        let mut cols = vec!["id".to_string()];
        for f in fields {
            cols.push(f.column_name.clone());
        }
        cols.push("created_at".to_string());
        cols.push("updated_at".to_string());
        cols.join(", ")
    }

    /// 构建 WHERE 条件
    fn build_where_clause(
        fields: &[&DataModelField],
        keyword: Option<&str>,
        soft_delete: bool,
    ) -> String {
        let mut conditions = Vec::new();

        if soft_delete {
            conditions.push("deleted_at IS NULL".to_string());
        }

        // 关键词搜索（在可搜索的字符串字段上）
        if let Some(kw) = keyword {
            if !kw.is_empty() {
                let search_fields: Vec<&DataModelField> = fields
                    .iter()
                    .filter(|f| {
                        f.searchable && matches!(f.field_type, FieldType::String | FieldType::Text)
                    })
                    .copied()
                    .collect();

                if !search_fields.is_empty() {
                    // 使用 ILIKE 进行模糊搜索（简化实现，生产环境建议用全文检索）
                    let search_conditions: Vec<String> = search_fields
                        .iter()
                        .map(|f| {
                            format!(
                                "{}::text ILIKE '%' || '{}' || '%'",
                                f.column_name,
                                kw.replace('\'', "''")
                            )
                        })
                        .collect();
                    conditions.push(format!("({})", search_conditions.join(" OR ")));
                }
            }
        }

        if conditions.is_empty() {
            "1=1".to_string()
        } else {
            conditions.join(" AND ")
        }
    }

    /// 构建 ORDER BY
    fn build_order_by(
        fields: &[&DataModelField],
        sort_by: Option<&str>,
        sort_order: Option<&str>,
    ) -> String {
        if let Some(sort_field_code) = sort_by {
            if let Some(field) = fields
                .iter()
                .find(|f| f.code == sort_field_code && f.sortable)
            {
                let order = match sort_order.unwrap_or("asc").to_lowercase().as_str() {
                    "desc" => "DESC",
                    _ => "ASC",
                };
                return format!("ORDER BY {} {}", field.column_name, order);
            }
        }

        "ORDER BY created_at DESC".to_string()
    }

    /// 将数据库行转换为 JSON
    fn row_to_json(row: &Row, fields: &[&DataModelField]) -> Value {
        let mut map = serde_json::Map::new();

        // id
        let id: Uuid = row.get("id");
        map.insert("id".to_string(), Value::String(id.to_string()));

        // 业务字段
        for field in fields {
            let value = Self::get_field_value(row, field);
            map.insert(field.code.clone(), value);
        }

        // created_at
        let created_at: chrono::DateTime<chrono::Utc> = row.get("created_at");
        map.insert(
            "created_at".to_string(),
            Value::String(created_at.to_rfc3339()),
        );

        // updated_at
        let updated_at: chrono::DateTime<chrono::Utc> = row.get("updated_at");
        map.insert(
            "updated_at".to_string(),
            Value::String(updated_at.to_rfc3339()),
        );

        Value::Object(map)
    }

    /// 从行中获取字段值
    fn get_field_value(row: &Row, field: &DataModelField) -> Value {
        let col = &field.column_name;
        match field.field_type {
            FieldType::String | FieldType::Text => {
                let v: Option<String> = row.get(col.as_str());
                match v {
                    Some(s) => Value::String(s),
                    None => Value::Null,
                }
            }
            FieldType::Integer => {
                let v: Option<i32> = row.get(col.as_str());
                match v {
                    Some(n) => Value::Number(serde_json::Number::from(n)),
                    None => Value::Null,
                }
            }
            FieldType::Float => {
                let v: Option<f64> = row.get(col.as_str());
                match v {
                    Some(n) => serde_json::Number::from_f64(n)
                        .map(Value::Number)
                        .unwrap_or(Value::Null),
                    None => Value::Null,
                }
            }
            FieldType::Boolean => {
                let v: Option<bool> = row.get(col.as_str());
                match v {
                    Some(b) => Value::Bool(b),
                    None => Value::Null,
                }
            }
            FieldType::Date => {
                let v: Option<chrono::NaiveDate> = row.get(col.as_str());
                match v {
                    Some(d) => Value::String(d.to_string()),
                    None => Value::Null,
                }
            }
            FieldType::DateTime => {
                let v: Option<chrono::DateTime<chrono::Utc>> = row.get(col.as_str());
                match v {
                    Some(dt) => Value::String(dt.to_rfc3339()),
                    None => Value::Null,
                }
            }
            FieldType::Json => {
                let v: Option<serde_json::Value> = row.get(col.as_str());
                v.unwrap_or(Value::Null)
            }
            FieldType::Uuid => {
                let v: Option<Uuid> = row.get(col.as_str());
                match v {
                    Some(u) => Value::String(u.to_string()),
                    None => Value::Null,
                }
            }
        }
    }

    /// 将 JSON 值转换为 SQL 参数
    fn json_to_sql_value(
        val: &Value,
        field_type: &FieldType,
    ) -> Box<dyn tokio_postgres::types::ToSql + Sync + Send> {
        match field_type {
            FieldType::String | FieldType::Text => {
                let s = val.as_str().unwrap_or("").to_string();
                Box::new(s)
            }
            FieldType::Integer => {
                let n = val.as_i64().unwrap_or(0) as i32;
                Box::new(n)
            }
            FieldType::Float => {
                let n = val.as_f64().unwrap_or(0.0);
                Box::new(n)
            }
            FieldType::Boolean => {
                let b = val.as_bool().unwrap_or(false);
                Box::new(b)
            }
            FieldType::Date => {
                let s = val.as_str().unwrap_or("").to_string();
                Box::new(s)
            }
            FieldType::DateTime => {
                let s = val.as_str().unwrap_or("").to_string();
                Box::new(s)
            }
            FieldType::Json => {
                let v = val.clone();
                Box::new(v)
            }
            FieldType::Uuid => {
                let s = val.as_str().unwrap_or("").to_string();
                let u = Uuid::parse_str(&s).unwrap_or_default();
                Box::new(u)
            }
        }
    }

    /// 加载模型及其字段
    pub async fn load_model_with_fields(
        pool: &DbPool,
        model_code: &str,
    ) -> anyhow::Result<(DataModel, Vec<DataModelField>)> {
        let model = DataModelRepository::find_by_code(pool, model_code)
            .await?
            .ok_or_else(|| anyhow::anyhow!("数据模型不存在: {}", model_code))?;

        let fields = DataModelRepository::get_model_fields(pool, model.id).await?;

        Ok((model, fields))
    }

    /// 向业务表添加列（添加字段时调用）
    pub async fn add_column(
        pool: &DbPool,
        table_name: &str,
        field: &DataModelField,
    ) -> anyhow::Result<()> {
        // 安全验证
        if !table_name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Err(anyhow::anyhow!("无效的表名: {}", table_name));
        }
        if !field
            .column_name
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_')
        {
            return Err(anyhow::anyhow!("无效的列名: {}", field.column_name));
        }

        let mut sql_parts: Vec<String> = Vec::new();

        // 基本列定义
        let col_def = format!(
            "ADD COLUMN IF NOT EXISTS {} {}",
            field.column_name,
            field.field_type.pg_type()
        );
        sql_parts.push(col_def);

        // 默认值
        if let Some(default) = &field.default_value {
            if !default.is_empty() {
                sql_parts.push(format!(
                    "ALTER COLUMN {} SET DEFAULT '{}'",
                    field.column_name,
                    default.replace('\'', "''")
                ));
            }
        }

        // NOT NULL 约束（有默认值时才能设置）
        if field.required && field.default_value.is_some() {
            sql_parts.push(format!("ALTER COLUMN {} SET NOT NULL", field.column_name));
        }

        let conn = pool.get().get().await?;

        for sql in &sql_parts {
            let alter_sql = format!("ALTER TABLE {} {}", table_name, sql);
            debug!("执行 ALTER TABLE: {}", alter_sql);
            conn.execute(&alter_sql, &[]).await?;
        }

        // 创建索引
        if field.unique_field {
            let idx_sql = format!(
                "CREATE UNIQUE INDEX IF NOT EXISTS idx_{}_{}_unique ON {} ({})",
                table_name, field.column_name, table_name, field.column_name
            );
            conn.execute(&idx_sql, &[]).await?;
        }
        if field.searchable {
            let idx_sql = format!(
                "CREATE INDEX IF NOT EXISTS idx_{}_{} ON {} ({})",
                table_name, field.column_name, table_name, field.column_name
            );
            conn.execute(&idx_sql, &[]).await?;
        }

        info!("业务表添加列成功: {}.{}", table_name, field.column_name);
        Ok(())
    }
}
