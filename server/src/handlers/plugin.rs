//! 插件管理 Handler
//!
//! 提供插件列表、启用/禁用、配置管理等接口。

use axum::extract::{Extension, Path, State};
use axum::http::{header, StatusCode};
use axum::Json;
use axum::response::IntoResponse;
use axum::response::Response;
use serde::Serialize;
use tracing::{info, warn};

use crate::middleware::permission::UserPermissions;
use crate::models::plugin::UpdatePluginConfigRequest;
use crate::repositories::plugin_repo::PluginRepository;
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
    total: usize,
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

// ==================== 插件管理接口 ====================

/// 获取插件列表
pub async fn list_plugins(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match PluginRepository::list_all(&state.db).await {
        Ok(plugins) => {
            let total = plugins.len();
            success_response(ListResponse { items: plugins, total })
        }
        Err(e) => {
            warn!("获取插件列表失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取插件列表失败")
        }
    }
}

/// 获取插件详情
pub async fn get_plugin(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(code): Path<String>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match PluginRepository::find_by_code(&state.db, &code).await {
        Ok(Some(plugin)) => success_response(plugin),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "插件不存在"),
        Err(e) => {
            warn!("获取插件失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取插件失败")
        }
    }
}

/// 更新插件配置（启用/禁用 + settings）
pub async fn update_plugin_config(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(code): Path<String>,
    Json(req): Json<UpdatePluginConfigRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 检查插件是否存在
    match PluginRepository::find_by_code(&state.db, &code).await {
        Ok(None) => {
            return error_response(StatusCode::NOT_FOUND, "插件不存在");
        }
        Err(e) => {
            warn!("检查插件失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
        _ => {}
    }

    match PluginRepository::update_config(
        &state.db,
        &code,
        req.enabled,
        req.settings.as_ref(),
    )
    .await
    {
        Ok(Some(plugin)) => {
            info!("插件配置更新成功: {}", code);
            success_response(plugin)
        }
        Ok(None) => error_response(StatusCode::NOT_FOUND, "插件不存在"),
        Err(e) => {
            warn!("更新插件配置失败: {} - {}", code, e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "更新插件配置失败")
        }
    }
}

/// 启用插件
pub async fn enable_plugin(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(code): Path<String>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match PluginRepository::set_enabled(&state.db, &code, true).await {
        Ok(Some(plugin)) => {
            info!("插件已启用: {}", code);
            success_response(plugin)
        }
        Ok(None) => error_response(StatusCode::NOT_FOUND, "插件不存在"),
        Err(e) => {
            warn!("启用插件失败: {} - {}", code, e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "启用插件失败")
        }
    }
}

/// 禁用插件
pub async fn disable_plugin(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(code): Path<String>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match PluginRepository::set_enabled(&state.db, &code, false).await {
        Ok(Some(plugin)) => {
            info!("插件已禁用: {}", code);
            success_response(plugin)
        }
        Ok(None) => error_response(StatusCode::NOT_FOUND, "插件不存在"),
        Err(e) => {
            warn!("禁用插件失败: {} - {}", code, e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "禁用插件失败")
        }
    }
}
