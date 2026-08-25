//! 审计日志 Handler
//!
//! 提供审计日志查询接口。

use axum::extract::{Extension, Path, Query, State};
use axum::http::{header, StatusCode};
use axum::Json;
use axum::response::IntoResponse;
use axum::response::Response;
use serde::Serialize;
use tracing::warn;
use uuid::Uuid;

use crate::middleware::permission::UserPermissions;
use crate::models::audit_log::AuditLogQuery;
use crate::repositories::audit_log_repo::AuditLogRepository;
use crate::state::AppState;

/// 统一响应格式
#[derive(Debug, Serialize)]
struct ApiResponse<T: Serialize> {
    code: u32,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<T>,
}

impl<T: Serialize> ApiResponse<T> {
    fn success(data: T) -> Self {
        Self {
            code: 0,
            message: "success".to_string(),
            data: Some(data),
        }
    }
}

/// 列表响应
#[derive(Debug, Serialize)]
struct ListResponse<T: Serialize> {
    items: Vec<T>,
    total: u64,
    page: u64,
    page_size: u64,
}

/// 错误响应
fn error_response(code: StatusCode, message: &str) -> Response {
    let body = serde_json::json!({
        "code": code.as_u16(),
        "message": message,
    });

    (
        code,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        body.to_string(),
    )
        .into_response()
}

/// 成功响应
fn success_response<T: Serialize>(data: T) -> Response {
    let body = ApiResponse::success(data);
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        serde_json::to_string(&body).unwrap_or_default(),
    )
        .into_response()
}

/// 检查是否是超级管理员
fn require_super_admin(permissions: &UserPermissions) -> Result<(), Response> {
    if !permissions.is_super_admin {
        return Err(error_response(
            StatusCode::FORBIDDEN,
            "需要超级管理员权限",
        ));
    }
    Ok(())
}

// ==================== 审计日志接口 ====================

/// 获取审计日志列表
pub async fn list_audit_logs(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Query(query): Query<AuditLogQuery>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    let page = query.page.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(20);
    let page_size = page_size.min(100);

    match AuditLogRepository::list(
        &state.db,
        page,
        page_size,
        query.user_id,
        query.action.as_deref(),
        query.resource_type.as_deref(),
        query.start_time.as_deref(),
        query.end_time.as_deref(),
        query.keyword.as_deref(),
    )
    .await
    {
        Ok((items, total)) => success_response(ListResponse {
            items,
            total,
            page,
            page_size,
        }),
        Err(e) => {
            warn!("获取审计日志列表失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取审计日志失败")
        }
    }
}

/// 获取审计日志详情
pub async fn get_audit_log(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match AuditLogRepository::find_by_id(&state.db, id).await {
        Ok(Some(log)) => success_response(log),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "审计日志不存在"),
        Err(e) => {
            warn!("获取审计日志失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取审计日志失败")
        }
    }
}
