//! RBAC 权限管理 Handler
//!
//! 提供角色管理、权限管理、用户角色分配、角色权限分配等接口。

use axum::extract::{Extension, Path, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::response::Response;
use axum::Json;
use serde::Serialize;
use tracing::{info, warn};
use uuid::Uuid;

use crate::middleware::auth::AuthUser;
use crate::middleware::permission::UserPermissions;
use crate::models::permission::{CreatePermissionRequest, UpdatePermissionRequest};
use crate::models::role::{AssignRolesRequest, CreateRoleRequest, UpdateRoleRequest};
use crate::repositories::permission_repo::PermissionRepository;
use crate::repositories::role_repo::RoleRepository;
use crate::repositories::user_repo::UserRepository;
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

/// 创建响应
fn created_response<T: Serialize>(data: T) -> Response {
    let body = ApiResponse::success(data);
    (
        StatusCode::CREATED,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        serde_json::to_string(&body).unwrap_or_default(),
    )
        .into_response()
}

/// 检查是否是超级管理员
fn require_super_admin(permissions: &UserPermissions) -> Result<(), Response> {
    if !permissions.is_super_admin {
        return Err(error_response(StatusCode::FORBIDDEN, "需要超级管理员权限"));
    }
    Ok(())
}

// ==================== 角色管理 ====================

/// 获取角色列表
pub async fn list_roles(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match RoleRepository::list_all(&state.db).await {
        Ok(roles) => {
            let total = roles.len();
            success_response(ListResponse {
                items: roles,
                total,
            })
        }
        Err(e) => {
            warn!("获取角色列表失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取角色列表失败")
        }
    }
}

/// 获取角色详情
pub async fn get_role(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match RoleRepository::find_by_id(&state.db, id).await {
        Ok(Some(role)) => success_response(role),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "角色不存在"),
        Err(e) => {
            warn!("获取角色失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取角色失败")
        }
    }
}

/// 创建角色
pub async fn create_role(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Json(req): Json<CreateRoleRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 验证
    if req.name.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "角色名称不能为空");
    }
    if req.code.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "角色编码不能为空");
    }

    // 检查编码是否已存在
    match RoleRepository::code_exists(&state.db, &req.code).await {
        Ok(true) => {
            return error_response(StatusCode::CONFLICT, "角色编码已存在");
        }
        Err(e) => {
            warn!("检查角色编码失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
        _ => {}
    }

    match RoleRepository::create(
        &state.db,
        &req.name,
        &req.code,
        req.description.as_deref(),
        req.sort_order,
    )
    .await
    {
        Ok(role) => {
            info!("角色创建成功: {}", role.code);
            created_response(role)
        }
        Err(e) => {
            warn!("创建角色失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "创建角色失败")
        }
    }
}

/// 更新角色
pub async fn update_role(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRoleRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 检查角色是否存在且不是超级管理员
    match RoleRepository::find_by_id(&state.db, id).await {
        Ok(Some(role)) => {
            if role.code == "super_admin" {
                return error_response(StatusCode::FORBIDDEN, "不能修改超级管理员角色");
            }
        }
        Ok(None) => {
            return error_response(StatusCode::NOT_FOUND, "角色不存在");
        }
        Err(e) => {
            warn!("检查角色失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
    }

    match RoleRepository::update(
        &state.db,
        id,
        req.name.as_deref(),
        req.description.as_deref(),
        req.sort_order,
        req.status.as_deref(),
    )
    .await
    {
        Ok(Some(role)) => {
            info!("角色更新成功: {}", role.code);
            success_response(role)
        }
        Ok(None) => error_response(StatusCode::NOT_FOUND, "角色不存在"),
        Err(e) => {
            warn!("更新角色失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "更新角色失败")
        }
    }
}

/// 删除角色
pub async fn delete_role(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match RoleRepository::delete(&state.db, id).await {
        Ok(true) => {
            info!("角色删除成功: {}", id);
            success_response(serde_json::json!({"success": true}))
        }
        Ok(false) => error_response(StatusCode::NOT_FOUND, "角色不存在或不能删除"),
        Err(e) => {
            warn!("删除角色失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "删除角色失败")
        }
    }
}

// ==================== 权限管理 ====================

/// 获取权限列表
pub async fn list_permissions(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match PermissionRepository::list_all(&state.db).await {
        Ok(perms) => {
            let total = perms.len();
            success_response(ListResponse {
                items: perms,
                total,
            })
        }
        Err(e) => {
            warn!("获取权限列表失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取权限列表失败")
        }
    }
}

/// 获取权限详情
pub async fn get_permission(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match PermissionRepository::find_by_id(&state.db, id).await {
        Ok(Some(perm)) => success_response(perm),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "权限不存在"),
        Err(e) => {
            warn!("获取权限失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取权限失败")
        }
    }
}

/// 创建权限
pub async fn create_permission(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Json(req): Json<CreatePermissionRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 验证
    if req.name.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "权限名称不能为空");
    }
    if req.code.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "权限编码不能为空");
    }

    // 检查编码是否已存在
    match PermissionRepository::code_exists(&state.db, &req.code).await {
        Ok(true) => {
            return error_response(StatusCode::CONFLICT, "权限编码已存在");
        }
        Err(e) => {
            warn!("检查权限编码失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
        _ => {}
    }

    match PermissionRepository::create(
        &state.db,
        &req.name,
        &req.code,
        req.description.as_deref(),
        req.type_.as_deref(),
        req.parent_id,
        req.sort_order,
    )
    .await
    {
        Ok(perm) => {
            info!("权限创建成功: {}", perm.code);
            created_response(perm)
        }
        Err(e) => {
            warn!("创建权限失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "创建权限失败")
        }
    }
}

/// 更新权限
pub async fn update_permission(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdatePermissionRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match PermissionRepository::update(
        &state.db,
        id,
        req.name.as_deref(),
        req.description.as_deref(),
        req.parent_id,
        req.sort_order,
        req.status.as_deref(),
    )
    .await
    {
        Ok(Some(perm)) => {
            info!("权限更新成功: {}", perm.code);
            success_response(perm)
        }
        Ok(None) => error_response(StatusCode::NOT_FOUND, "权限不存在"),
        Err(e) => {
            warn!("更新权限失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "更新权限失败")
        }
    }
}

/// 删除权限
pub async fn delete_permission(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match PermissionRepository::delete(&state.db, id).await {
        Ok(true) => {
            info!("权限删除成功: {}", id);
            success_response(serde_json::json!({"success": true}))
        }
        Ok(false) => error_response(StatusCode::NOT_FOUND, "权限不存在"),
        Err(e) => {
            warn!("删除权限失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "删除权限失败")
        }
    }
}

// ==================== 角色-权限关联 ====================

/// 获取角色的权限列表
pub async fn get_role_permissions(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(role_id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 检查角色是否存在
    match RoleRepository::find_by_id(&state.db, role_id).await {
        Ok(None) => {
            return error_response(StatusCode::NOT_FOUND, "角色不存在");
        }
        Err(e) => {
            warn!("检查角色失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
        _ => {}
    }

    match PermissionRepository::get_role_permissions(&state.db, role_id).await {
        Ok(perms) => {
            let total = perms.len();
            success_response(ListResponse {
                items: perms,
                total,
            })
        }
        Err(e) => {
            warn!("获取角色权限失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取角色权限失败")
        }
    }
}

/// 分配权限给角色
pub async fn assign_permissions_to_role(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(role_id): Path<Uuid>,
    Json(req): Json<crate::models::permission::AssignPermissionsRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 检查角色是否存在且不是超级管理员
    match RoleRepository::find_by_id(&state.db, role_id).await {
        Ok(Some(role)) => {
            if role.code == "super_admin" {
                return error_response(StatusCode::FORBIDDEN, "不能修改超级管理员的权限");
            }
        }
        Ok(None) => {
            return error_response(StatusCode::NOT_FOUND, "角色不存在");
        }
        Err(e) => {
            warn!("检查角色失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
    }

    match PermissionRepository::assign_permissions_to_role(&state.db, role_id, &req.permission_ids)
        .await
    {
        Ok(_) => {
            info!("角色权限分配成功: role_id={}", role_id);
            success_response(serde_json::json!({"success": true}))
        }
        Err(e) => {
            warn!("分配角色权限失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "分配权限失败")
        }
    }
}

// ==================== 用户-角色关联 ====================

/// 获取用户的角色列表
pub async fn get_user_roles(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(user_id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 检查用户是否存在
    match UserRepository::find_by_id(&state.db, user_id).await {
        Ok(None) => {
            return error_response(StatusCode::NOT_FOUND, "用户不存在");
        }
        Err(e) => {
            warn!("检查用户失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
        _ => {}
    }

    match RoleRepository::get_user_roles(&state.db, user_id).await {
        Ok(roles) => {
            let total = roles.len();
            success_response(ListResponse {
                items: roles,
                total,
            })
        }
        Err(e) => {
            warn!("获取用户角色失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取用户角色失败")
        }
    }
}

/// 分配角色给用户
pub async fn assign_roles_to_user(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(user_id): Path<Uuid>,
    Json(req): Json<AssignRolesRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 检查用户是否存在
    match UserRepository::find_by_id(&state.db, user_id).await {
        Ok(None) => {
            return error_response(StatusCode::NOT_FOUND, "用户不存在");
        }
        Err(e) => {
            warn!("检查用户失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
        _ => {}
    }

    match RoleRepository::assign_roles_to_user(&state.db, user_id, &req.role_ids).await {
        Ok(_) => {
            info!("用户角色分配成功: user_id={}", user_id);
            success_response(serde_json::json!({"success": true}))
        }
        Err(e) => {
            warn!("分配用户角色失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "分配角色失败")
        }
    }
}

/// 获取当前用户的权限列表
pub async fn my_permissions(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Extension(_user_perms): Extension<UserPermissions>,
) -> Response {
    // 获取完整的权限对象列表
    match PermissionRepository::get_user_permissions(&state.db, auth_user.user_id).await {
        Ok(perms) => {
            let total = perms.len();
            success_response(ListResponse {
                items: perms,
                total,
            })
        }
        Err(e) => {
            warn!("获取用户权限失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取权限失败")
        }
    }
}

/// 获取当前用户的角色列表
pub async fn my_roles(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
) -> Response {
    match RoleRepository::get_user_roles(&state.db, auth_user.user_id).await {
        Ok(roles) => {
            let total = roles.len();
            success_response(ListResponse {
                items: roles,
                total,
            })
        }
        Err(e) => {
            warn!("获取用户角色失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取角色失败")
        }
    }
}
