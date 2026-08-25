//! 认证中间件
//!
//! 从请求头中提取 JWT Token，验证并将用户信息注入请求扩展。

use axum::body::Body;
use axum::extract::State;
use axum::http::{header, Request, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use tracing::warn;
use uuid::Uuid;

use crate::state::AppState;
use crate::utils::jwt::Claims;

/// 已认证用户信息（注入请求扩展）
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub username: String,
    pub claims: Claims,
}

/// 认证错误响应
#[derive(Debug, Serialize)]
struct AuthError {
    code: u16,
    message: String,
}

/// 认证中间件
///
/// 从 Authorization 请求头中提取 Bearer Token，验证通过后将用户信息注入请求扩展。
/// 验证失败返回 401 Unauthorized。
pub async fn auth_middleware(
    State(state): State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, Response> {
    // 从请求头获取 Authorization
    let auth_header = request
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok());

    let token = match auth_header {
        Some(header_value) => {
            // 解析 Bearer Token
            if let Some(token) = header_value.strip_prefix("Bearer ") {
                token.trim().to_string()
            } else {
                return Err(unauthorized_response("无效的 Authorization 格式"));
            }
        }
        None => {
            return Err(unauthorized_response("缺少 Authorization 请求头"));
        }
    };

    // 验证 Token
    let claims = match state.jwt.verify_access_token(&token) {
        Ok(claims) => claims,
        Err(e) => {
            warn!("Token 验证失败: {}", e);
            return Err(unauthorized_response("Token 无效或已过期"));
        }
    };

    // 解析用户 ID
    let user_id = match claims.user_id() {
        Ok(id) => id,
        Err(e) => {
            warn!("解析用户ID失败: {}", e);
            return Err(unauthorized_response("Token 无效"));
        }
    };

    // 将认证用户信息注入请求扩展
    let auth_user = AuthUser {
        user_id,
        username: claims.username.clone(),
        claims,
    };

    let mut request = request;
    request.extensions_mut().insert(auth_user);

    Ok(next.run(request).await)
}

/// 生成 401 响应
fn unauthorized_response(message: &str) -> Response {
    let body = AuthError {
        code: 401,
        message: message.to_string(),
    };

    (
        StatusCode::UNAUTHORIZED,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        serde_json::to_string(&body)
            .unwrap_or_else(|_| r#"{"code":401,"message":"Unauthorized"}"#.to_string()),
    )
        .into_response()
}
