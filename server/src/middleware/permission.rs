//! 权限中间件
//!
//! 基于 RBAC 的权限检查，验证用户是否拥有访问资源所需的权限。

use std::collections::HashSet;

use axum::body::Body;
use axum::extract::{Extension, State};
use axum::http::{header, Request, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use tracing::warn;

use crate::middleware::auth::AuthUser;
use crate::repositories::permission_repo::PermissionRepository;
use crate::repositories::role_repo::RoleRepository;
use crate::state::AppState;

/// 权限错误响应
#[derive(Debug, Serialize)]
struct PermissionError {
    code: u16,
    message: String,
}

/// 权限检查结果（缓存到请求扩展中）
#[derive(Debug, Clone)]
pub struct UserPermissions {
    pub roles: Vec<String>,
    pub permissions: HashSet<String>,
    pub is_super_admin: bool,
}

/// 权限中间件
///
/// 加载用户的所有角色和权限，缓存到请求扩展中，供后续 handler 使用。
/// 此中间件应在 auth_middleware 之后使用。
pub async fn permission_middleware(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, Response> {
    let user_id = auth_user.user_id;

    // 检查是否是超级管理员
    let is_super_admin = match PermissionRepository::is_super_admin(&state.db, user_id).await {
        Ok(v) => v,
        Err(e) => {
            warn!("检查超级管理员权限失败: {}", e);
            return Err(forbidden_response("权限检查失败"));
        }
    };

    // 获取用户角色编码列表
    let roles = match RoleRepository::get_user_roles(&state.db, user_id).await {
        Ok(role_list) => role_list.into_iter().map(|r| r.code).collect(),
        Err(e) => {
            warn!("获取用户角色失败: {}", e);
            return Err(forbidden_response("获取用户权限失败"));
        }
    };

    // 获取用户权限编码列表
    let permissions =
        match PermissionRepository::get_user_permission_codes(&state.db, user_id).await {
            Ok(perm_list) => perm_list.into_iter().collect(),
            Err(e) => {
                warn!("获取用户权限失败: {}", e);
                return Err(forbidden_response("获取用户权限失败"));
            }
        };

    let user_permissions = UserPermissions {
        roles,
        permissions,
        is_super_admin,
    };

    let mut request = request;
    request.extensions_mut().insert(user_permissions);

    Ok(next.run(request).await)
}

/// 生成 403 响应
fn forbidden_response(message: &str) -> Response {
    let body = PermissionError {
        code: 403,
        message: message.to_string(),
    };

    (
        StatusCode::FORBIDDEN,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        serde_json::to_string(&body)
            .unwrap_or_else(|_| r#"{"code":403,"message":"Forbidden"}"#.to_string()),
    )
        .into_response()
}
