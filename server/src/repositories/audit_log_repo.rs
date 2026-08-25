//! 审计日志仓库
//!
//! 封装审计日志相关的数据库操作。

use crate::db::DbPool;
use crate::models::audit_log::AuditLog;

/// 审计日志仓库
pub struct AuditLogRepository;

impl AuditLogRepository {
    /// 创建审计日志
    #[allow(clippy::too_many_arguments)]
    pub async fn create(
        pool: &DbPool,
        user_id: Option<uuid::Uuid>,
        username: Option<&str>,
        action: &str,
        resource_type: &str,
        resource_id: Option<&str>,
        method: Option<&str>,
        path: Option<&str>,
        ip: Option<&str>,
        user_agent: Option<&str>,
        status_code: Option<i32>,
        request_data: Option<&serde_json::Value>,
        response_data: Option<&serde_json::Value>,
        duration_ms: Option<i32>,
    ) -> anyhow::Result<AuditLog> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "INSERT INTO sys_audit_logs 
                    (user_id, username, action, resource_type, resource_id,
                     method, path, ip, user_agent, status_code,
                     request_data, response_data, duration_ms)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
                 RETURNING id, user_id, username, action, resource_type, resource_id,
                           method, path, ip, user_agent, status_code,
                           request_data, response_data, duration_ms, created_at",
                &[
                    &user_id,
                    &username,
                    &action,
                    &resource_type,
                    &resource_id,
                    &method,
                    &path,
                    &ip,
                    &user_agent,
                    &status_code,
                    &request_data,
                    &response_data,
                    &duration_ms,
                ],
            )
            .await?;

        Ok(AuditLog::from_row(&row))
    }

    /// 分页查询审计日志
    pub async fn list(
        pool: &DbPool,
        page: u64,
        page_size: u64,
        user_id: Option<uuid::Uuid>,
        action: Option<&str>,
        resource_type: Option<&str>,
        start_time: Option<&str>,
        end_time: Option<&str>,
        keyword: Option<&str>,
    ) -> anyhow::Result<(Vec<AuditLog>, u64)> {
        // 使用字符串拼接构建 WHERE（参数值在外部做了校验，且用于展示型查询）
        let mut conditions = Vec::new();

        if let Some(uid) = user_id {
            conditions.push(format!("user_id = '{}'", uid));
        }

        if let Some(act) = action {
            conditions.push(format!("action = '{}'", act.replace('\'', "''")));
        }

        if let Some(rt) = resource_type {
            conditions.push(format!("resource_type = '{}'", rt.replace('\'', "''")));
        }

        if let Some(st) = start_time {
            conditions.push(format!("created_at >= '{}'", st.replace('\'', "''")));
        }

        if let Some(et) = end_time {
            conditions.push(format!("created_at <= '{}'", et.replace('\'', "''")));
        }

        if let Some(kw) = keyword {
            if !kw.is_empty() {
                let safe_kw = kw.replace('\'', "''");
                conditions.push(format!(
                    "(username::text ILIKE '%{}%' OR action::text ILIKE '%{}%' OR resource_type::text ILIKE '%{}%')",
                    safe_kw, safe_kw, safe_kw
                ));
            }
        }

        let where_clause = if conditions.is_empty() {
            "1=1".to_string()
        } else {
            conditions.join(" AND ")
        };

        let offset = (page.saturating_sub(1)) * page_size;

        // 查询总数
        let count_sql = format!(
            "SELECT COUNT(*) FROM sys_audit_logs WHERE {}",
            where_clause
        );

        let conn = pool.get().get().await?;
        let count_row = conn.query_one(&count_sql, &[]).await?;
        let total: i64 = count_row.get(0);

        // 查询数据
        let data_sql = format!(
            "SELECT id, user_id, username, action, resource_type, resource_id,
                    method, path, ip, user_agent, status_code,
                    request_data, response_data, duration_ms, created_at
             FROM sys_audit_logs
             WHERE {}
             ORDER BY created_at DESC
             LIMIT {} OFFSET {}",
            where_clause,
            page_size,
            offset
        );

        let rows = conn.query(&data_sql, &[]).await?;
        let items: Vec<AuditLog> = rows.iter().map(AuditLog::from_row).collect();

        Ok((items, total as u64))
    }

    /// 获取审计日志详情
    pub async fn find_by_id(
        pool: &DbPool,
        log_id: uuid::Uuid,
    ) -> anyhow::Result<Option<AuditLog>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, user_id, username, action, resource_type, resource_id,
                        method, path, ip, user_agent, status_code,
                        request_data, response_data, duration_ms, created_at
                 FROM sys_audit_logs
                 WHERE id = $1
                 LIMIT 1",
                &[&log_id],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(AuditLog::from_row(&rows[0])))
        }
    }
}
