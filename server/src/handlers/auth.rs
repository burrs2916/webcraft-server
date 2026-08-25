//! 认证 Handler
//!
//! 提供用户注册、登录、刷新 Token、获取当前用户信息等接口。

use axum::extract::{Extension, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::response::Response;
use axum::Json;
use serde::Serialize;
use tracing::{info, warn};

use crate::middleware::auth::AuthUser;
use crate::models::user::{
    LoginRequest, LoginResponse, RefreshTokenRequest, RegisterRequest, UserInfo,
};
use crate::repositories::user_repo::UserRepository;
use crate::state::AppState;
use crate::utils::hash;
use crate::utils::jwt::TokenPair;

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

/// 创建响应（指定状态码）
fn created_response<T: Serialize>(data: T) -> Response {
    let body = ApiResponse::success(data);
    (
        StatusCode::CREATED,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        serde_json::to_string(&body).unwrap_or_default(),
    )
        .into_response()
}

/// 用户注册
pub async fn register(State(state): State<AppState>, Json(req): Json<RegisterRequest>) -> Response {
    // 验证用户名
    if req.username.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "用户名不能为空");
    }
    if req.username.len() < 3 || req.username.len() > 50 {
        return error_response(StatusCode::BAD_REQUEST, "用户名长度必须在 3-50 个字符之间");
    }

    // 验证密码
    if req.password.len() < 6 {
        return error_response(StatusCode::BAD_REQUEST, "密码长度不能少于 6 个字符");
    }

    // 检查用户名是否已存在
    match UserRepository::username_exists(&state.db, &req.username).await {
        Ok(true) => {
            return error_response(StatusCode::CONFLICT, "用户名已存在");
        }
        Err(e) => {
            warn!("检查用户名失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
        _ => {}
    }

    // 如果提供了邮箱，检查邮箱是否已存在
    if let Some(email) = &req.email {
        if !email.is_empty() {
            match UserRepository::email_exists(&state.db, email).await {
                Ok(true) => {
                    return error_response(StatusCode::CONFLICT, "邮箱已被注册");
                }
                Err(e) => {
                    warn!("检查邮箱失败: {}", e);
                    return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
                }
                _ => {}
            }
        }
    }

    // 创建用户
    let email_str = req.email.as_deref();
    let nickname_str = req.nickname.as_deref();

    match UserRepository::create(
        &state.db,
        &req.username,
        &req.password,
        email_str,
        nickname_str,
    )
    .await
    {
        Ok(user) => {
            info!("用户注册成功: {}", user.username);
            let user_info = UserInfo::from(user);
            created_response(user_info)
        }
        Err(e) => {
            warn!("用户注册失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "注册失败，请稍后重试")
        }
    }
}

/// 用户登录
pub async fn login(State(state): State<AppState>, Json(req): Json<LoginRequest>) -> Response {
    // 查找用户
    let user = match UserRepository::find_by_username(&state.db, &req.username).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            warn!("登录失败，用户不存在: {}", req.username);
            return error_response(StatusCode::UNAUTHORIZED, "用户名或密码错误");
        }
        Err(e) => {
            warn!("查询用户失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
    };

    // 检查用户状态
    if !user.is_active() {
        warn!("登录失败，用户已被禁用: {}", user.username);
        return error_response(StatusCode::UNAUTHORIZED, "账号已被禁用，请联系管理员");
    }

    // 验证密码
    if !hash::verify_password(&req.password, &user.password_hash) {
        warn!("登录失败，密码错误: {}", user.username);
        return error_response(StatusCode::UNAUTHORIZED, "用户名或密码错误");
    }

    // 生成 Token
    let tokens = match state.jwt.generate_tokens(user.id, &user.username) {
        Ok(t) => t,
        Err(e) => {
            warn!("生成 Token 失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "登录失败，请稍后重试");
        }
    };

    // 更新最后登录信息
    let _ = UserRepository::update_last_login(&state.db, user.id, None).await;

    info!("用户登录成功: {}", user.username);

    let response = LoginResponse {
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        token_type: tokens.token_type,
        expires_in: tokens.expires_in,
        user: UserInfo::from(user),
    };

    success_response(response)
}

/// 刷新 Token
pub async fn refresh_token(
    State(state): State<AppState>,
    Json(req): Json<RefreshTokenRequest>,
) -> Response {
    // 验证刷新 Token
    let claims = match state.jwt.verify_refresh_token(&req.refresh_token) {
        Ok(c) => c,
        Err(e) => {
            warn!("刷新 Token 验证失败: {}", e);
            return error_response(StatusCode::UNAUTHORIZED, "刷新 Token 无效或已过期");
        }
    };

    let user_id = match claims.user_id() {
        Ok(id) => id,
        Err(e) => {
            warn!("解析用户ID失败: {}", e);
            return error_response(StatusCode::UNAUTHORIZED, "Token 无效");
        }
    };

    // 查找用户
    let user = match UserRepository::find_by_id(&state.db, user_id).await {
        Ok(Some(user)) => user,
        Ok(None) => {
            warn!("刷新 Token 失败，用户不存在: {}", user_id);
            return error_response(StatusCode::UNAUTHORIZED, "用户不存在");
        }
        Err(e) => {
            warn!("查询用户失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
    };

    if !user.is_active() {
        return error_response(StatusCode::UNAUTHORIZED, "账号已被禁用");
    }

    // 生成新的 Token 对
    let tokens = match state.jwt.generate_tokens(user.id, &user.username) {
        Ok(t) => t,
        Err(e) => {
            warn!("生成 Token 失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "刷新失败，请稍后重试");
        }
    };

    info!("Token 刷新成功: {}", user.username);

    let token_pair = TokenPair {
        access_token: tokens.access_token,
        refresh_token: tokens.refresh_token,
        token_type: tokens.token_type,
        expires_in: tokens.expires_in,
    };

    success_response(token_pair)
}

/// 获取当前用户信息
pub async fn me(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
) -> Response {
    match UserRepository::find_by_id(&state.db, auth_user.user_id).await {
        Ok(Some(user)) => {
            let user_info = UserInfo::from(user);
            success_response(user_info)
        }
        Ok(None) => error_response(StatusCode::NOT_FOUND, "用户不存在"),
        Err(e) => {
            warn!("查询用户失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误")
        }
    }
}
