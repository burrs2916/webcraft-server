//! 数据模型管理 Handler
//!
//! 提供数据模型和字段的 CRUD 管理接口。

use axum::extract::{Extension, Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::response::Response;
use axum::Json;
use serde::{Deserialize, Serialize};
use tracing::{info, warn};
use uuid::Uuid;

use crate::engine::data_model::DataModelEngine;
use crate::middleware::auth::AuthUser;
use crate::middleware::permission::UserPermissions;
use crate::models::data_model::{
    CreateDataModelRequest, CreateFieldRequest, DataModelField, UpdateDataModelRequest,
    UpdateFieldRequest,
};
use crate::repositories::data_model_repo::DataModelRepository;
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

/// 分页查询参数
#[derive(Debug, Deserialize)]
pub struct ListQuery {
    pub page: Option<u64>,
    pub page_size: Option<u64>,
    pub keyword: Option<String>,
    pub sort_by: Option<String>,
    pub sort_order: Option<String>,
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

// ==================== 数据模型管理 ====================

/// 获取数据模型列表
pub async fn list_models(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match DataModelRepository::list_all(&state.db).await {
        Ok(models) => {
            let total = models.len();
            success_response(ListResponse {
                items: models,
                total,
            })
        }
        Err(e) => {
            warn!("获取数据模型列表失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取数据模型列表失败")
        }
    }
}

/// 获取数据模型详情
pub async fn get_model(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match DataModelRepository::find_by_id(&state.db, id).await {
        Ok(Some(model)) => success_response(model),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "数据模型不存在"),
        Err(e) => {
            warn!("获取数据模型失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取数据模型失败")
        }
    }
}

/// 创建数据模型
pub async fn create_model(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    Extension(permissions): Extension<UserPermissions>,
    Json(req): Json<CreateDataModelRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 验证
    if req.name.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "模型名称不能为空");
    }
    if req.code.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "模型编码不能为空");
    }
    if req.table_name.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "表名不能为空");
    }

    // 验证表名安全
    if !req
        .table_name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_')
    {
        return error_response(StatusCode::BAD_REQUEST, "表名只能包含字母、数字和下划线");
    }

    // 检查编码是否已存在
    match DataModelRepository::code_exists(&state.db, &req.code).await {
        Ok(true) => {
            return error_response(StatusCode::CONFLICT, "模型编码已存在");
        }
        Err(e) => {
            warn!("检查模型编码失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
        _ => {}
    }

    // 检查表名是否已存在
    match DataModelRepository::table_name_exists(&state.db, &req.table_name).await {
        Ok(true) => {
            return error_response(StatusCode::CONFLICT, "表名已存在");
        }
        Err(e) => {
            warn!("检查表名失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
        _ => {}
    }

    // 创建模型
    match DataModelRepository::create(
        &state.db,
        &req.name,
        &req.code,
        &req.table_name,
        req.description.as_deref(),
        req.icon.as_deref(),
        req.sort_order,
        req.soft_delete,
        Some(auth_user.user_id),
    )
    .await
    {
        Ok(model) => {
            // 自动创建数据库表（空表，只有系统字段）
            match DataModelEngine::create_table(&state.db, &model, &[]).await {
                Ok(_) => {
                    info!("数据模型创建成功: {}", model.code);
                }
                Err(e) => {
                    warn!("创建数据表失败: {}", e);
                    // 表创建失败不影响模型记录的创建，但记录警告
                }
            }
            created_response(model)
        }
        Err(e) => {
            warn!("创建数据模型失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "创建数据模型失败")
        }
    }
}

/// 更新数据模型
pub async fn update_model(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateDataModelRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match DataModelRepository::update(
        &state.db,
        id,
        req.name.as_deref(),
        req.description.as_deref(),
        req.icon.as_deref(),
        req.sort_order,
        req.status.as_deref(),
        req.enable_list,
        req.enable_create,
        req.enable_read,
        req.enable_update,
        req.enable_delete,
        req.enable_export,
    )
    .await
    {
        Ok(Some(model)) => {
            info!("数据模型更新成功: {}", model.code);
            success_response(model)
        }
        Ok(None) => error_response(StatusCode::NOT_FOUND, "数据模型不存在"),
        Err(e) => {
            warn!("更新数据模型失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "更新数据模型失败")
        }
    }
}

/// 删除数据模型
pub async fn delete_model(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match DataModelRepository::delete(&state.db, id).await {
        Ok(true) => {
            info!("数据模型删除成功: {}", id);
            success_response(serde_json::json!({"success": true}))
        }
        Ok(false) => error_response(StatusCode::NOT_FOUND, "数据模型不存在"),
        Err(e) => {
            warn!("删除数据模型失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "删除数据模型失败")
        }
    }
}

// ==================== 字段管理 ====================

/// 获取模型的字段列表
pub async fn list_fields(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(model_id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 检查模型是否存在
    match DataModelRepository::find_by_id(&state.db, model_id).await {
        Ok(None) => {
            return error_response(StatusCode::NOT_FOUND, "数据模型不存在");
        }
        Err(e) => {
            warn!("检查数据模型失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
        _ => {}
    }

    match DataModelRepository::get_model_fields(&state.db, model_id).await {
        Ok(fields) => {
            let total = fields.len();
            success_response(ListResponse {
                items: fields,
                total,
            })
        }
        Err(e) => {
            warn!("获取字段列表失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取字段列表失败")
        }
    }
}

/// 获取字段详情
pub async fn get_field(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path((_model_id, field_id)): Path<(Uuid, Uuid)>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match DataModelRepository::find_field_by_id(&state.db, field_id).await {
        Ok(Some(field)) => success_response(field),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "字段不存在"),
        Err(e) => {
            warn!("获取字段失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取字段失败")
        }
    }
}

/// 添加字段
pub async fn create_field(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(model_id): Path<Uuid>,
    Json(req): Json<CreateFieldRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 检查模型是否存在
    let model = match DataModelRepository::find_by_id(&state.db, model_id).await {
        Ok(Some(m)) => m,
        Ok(None) => {
            return error_response(StatusCode::NOT_FOUND, "数据模型不存在");
        }
        Err(e) => {
            warn!("检查数据模型失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "服务器内部错误");
        }
    };

    // 验证
    if req.name.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "字段名称不能为空");
    }
    if req.code.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "字段编码不能为空");
    }
    if req.column_name.trim().is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "列名不能为空");
    }

    // 验证列名安全
    if !req
        .column_name
        .chars()
        .all(|c| c.is_alphanumeric() || c == '_')
    {
        return error_response(StatusCode::BAD_REQUEST, "列名只能包含字母、数字和下划线");
    }

    // 添加字段
    match DataModelRepository::add_field(
        &state.db,
        model_id,
        &req.name,
        &req.code,
        &req.field_type,
        &req.column_name,
        req.label.as_deref(),
        req.description.as_deref(),
        req.default_value.as_deref(),
        req.placeholder.as_deref(),
        req.sort_order,
        req.required,
        req.unique_field,
        req.searchable,
        req.sortable,
        req.list_show,
        req.form_show,
        req.read_only,
        req.min_length,
        req.max_length,
        req.options.as_ref(),
        req.validation.as_ref(),
        req.component_type.as_deref(),
    )
    .await
    {
        Ok(field) => {
            // 自动向业务表添加列
            match DataModelEngine::add_column(&state.db, &model.table_name, &field).await {
                Ok(_) => {
                    info!("字段添加成功: {} -> {}", model.code, field.code);
                }
                Err(e) => {
                    warn!("添加字段到业务表失败: {}", e);
                    // 列添加失败不影响字段记录的创建，但记录警告
                }
            }
            created_response(field)
        }
        Err(e) => {
            warn!("添加字段失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "添加字段失败")
        }
    }
}

/// 更新字段
pub async fn update_field(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path((_model_id, field_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateFieldRequest>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match DataModelRepository::update_field(
        &state.db,
        field_id,
        req.name.as_deref(),
        req.label.as_deref(),
        req.description.as_deref(),
        req.default_value.as_deref(),
        req.placeholder.as_deref(),
        req.sort_order,
        req.required,
        req.searchable,
        req.sortable,
        req.list_show,
        req.form_show,
        req.read_only,
        req.min_length,
        req.max_length,
        req.options.as_ref(),
        req.validation.as_ref(),
        req.component_type.as_deref(),
        req.status.as_deref(),
    )
    .await
    {
        Ok(Some(field)) => {
            info!("字段更新成功: {}", field.code);
            success_response(field)
        }
        Ok(None) => error_response(StatusCode::NOT_FOUND, "字段不存在"),
        Err(e) => {
            warn!("更新字段失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "更新字段失败")
        }
    }
}

/// 删除字段
pub async fn delete_field(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path((_model_id, field_id)): Path<(Uuid, Uuid)>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    match DataModelRepository::delete_field(&state.db, field_id).await {
        Ok(true) => {
            info!("字段删除成功: {}", field_id);
            success_response(serde_json::json!({"success": true}))
        }
        Ok(false) => error_response(StatusCode::NOT_FOUND, "字段不存在"),
        Err(e) => {
            warn!("删除字段失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "删除字段失败")
        }
    }
}

// ==================== 动态数据 CRUD API（面向业务用户） ====================

/// 动态数据列表查询
pub async fn data_list(
    State(state): State<AppState>,
    Extension(_auth_user): Extension<AuthUser>,
    Extension(_permissions): Extension<UserPermissions>,
    Path(model_code): Path<String>,
    Query(query): Query<ListQuery>,
) -> Response {
    // 加载模型和字段
    let (model, fields) =
        match DataModelEngine::load_model_with_fields(&state.db, &model_code).await {
            Ok(mf) => mf,
            Err(e) => {
                warn!("加载数据模型失败: {} - {}", model_code, e);
                return error_response(StatusCode::NOT_FOUND, "数据模型不存在");
            }
        };

    // 检查模型状态
    if !model.is_active() {
        return error_response(StatusCode::FORBIDDEN, "数据模型已禁用");
    }

    // 检查列表权限
    if !model.enable_list {
        return error_response(StatusCode::FORBIDDEN, "该模型不允许列表查询");
    }

    let page = query.page.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(20);
    let page_size = page_size.min(100); // 限制最大每页数量

    match DataModelEngine::list(
        &state.db,
        &model,
        &fields,
        page,
        page_size,
        query.keyword.as_deref(),
        query.sort_by.as_deref(),
        query.sort_order.as_deref(),
    )
    .await
    {
        Ok((items, total)) => success_response(serde_json::json!({
            "items": items,
            "total": total,
            "page": page,
            "page_size": page_size,
        })),
        Err(e) => {
            warn!("动态数据列表查询失败: {} - {}", model_code, e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "查询失败")
        }
    }
}

/// 动态数据详情查询
pub async fn data_get(
    State(state): State<AppState>,
    Extension(_auth_user): Extension<AuthUser>,
    Extension(_permissions): Extension<UserPermissions>,
    Path((model_code, id)): Path<(String, Uuid)>,
) -> Response {
    let (model, fields) =
        match DataModelEngine::load_model_with_fields(&state.db, &model_code).await {
            Ok(mf) => mf,
            Err(e) => {
                warn!("加载数据模型失败: {} - {}", model_code, e);
                return error_response(StatusCode::NOT_FOUND, "数据模型不存在");
            }
        };

    if !model.is_active() {
        return error_response(StatusCode::FORBIDDEN, "数据模型已禁用");
    }

    if !model.enable_read {
        return error_response(StatusCode::FORBIDDEN, "该模型不允许查看详情");
    }

    match DataModelEngine::get_by_id(&state.db, &model, &fields, id).await {
        Ok(Some(data)) => success_response(data),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "记录不存在"),
        Err(e) => {
            warn!("动态数据详情查询失败: {} - {} - {}", model_code, id, e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "查询失败")
        }
    }
}

/// 动态数据创建
pub async fn data_create(
    State(state): State<AppState>,
    Extension(_auth_user): Extension<AuthUser>,
    Extension(_permissions): Extension<UserPermissions>,
    Path(model_code): Path<String>,
    Json(data): Json<serde_json::Value>,
) -> Response {
    let (model, fields) =
        match DataModelEngine::load_model_with_fields(&state.db, &model_code).await {
            Ok(mf) => mf,
            Err(e) => {
                warn!("加载数据模型失败: {} - {}", model_code, e);
                return error_response(StatusCode::NOT_FOUND, "数据模型不存在");
            }
        };

    if !model.is_active() {
        return error_response(StatusCode::FORBIDDEN, "数据模型已禁用");
    }

    if !model.enable_create {
        return error_response(StatusCode::FORBIDDEN, "该模型不允许创建记录");
    }

    // 验证必填字段
    let active_fields: Vec<&DataModelField> = fields
        .iter()
        .filter(|f| f.is_active() && !f.read_only)
        .collect();

    for field in &active_fields {
        if field.required && field.default_value.is_none() {
            if !data.get(&field.code).is_some_and(|v| !v.is_null()) {
                return error_response(
                    StatusCode::BAD_REQUEST,
                    &format!("缺少必填字段: {}", field.name),
                );
            }
        }
    }

    match DataModelEngine::create(&state.db, &model, &fields, &data).await {
        Ok(result) => {
            info!("动态数据创建成功: {} -> {:?}", model_code, result.get("id"));
            created_response(result)
        }
        Err(e) => {
            warn!("动态数据创建失败: {} - {}", model_code, e);
            error_response(StatusCode::BAD_REQUEST, &format!("创建失败: {}", e))
        }
    }
}

/// 动态数据更新
pub async fn data_update(
    State(state): State<AppState>,
    Extension(_auth_user): Extension<AuthUser>,
    Extension(_permissions): Extension<UserPermissions>,
    Path((model_code, id)): Path<(String, Uuid)>,
    Json(data): Json<serde_json::Value>,
) -> Response {
    let (model, fields) =
        match DataModelEngine::load_model_with_fields(&state.db, &model_code).await {
            Ok(mf) => mf,
            Err(e) => {
                warn!("加载数据模型失败: {} - {}", model_code, e);
                return error_response(StatusCode::NOT_FOUND, "数据模型不存在");
            }
        };

    if !model.is_active() {
        return error_response(StatusCode::FORBIDDEN, "数据模型已禁用");
    }

    if !model.enable_update {
        return error_response(StatusCode::FORBIDDEN, "该模型不允许更新记录");
    }

    match DataModelEngine::update(&state.db, &model, &fields, id, &data).await {
        Ok(Some(result)) => {
            info!("动态数据更新成功: {} -> {}", model_code, id);
            success_response(result)
        }
        Ok(None) => error_response(StatusCode::NOT_FOUND, "记录不存在"),
        Err(e) => {
            warn!("动态数据更新失败: {} - {} - {}", model_code, id, e);
            error_response(StatusCode::BAD_REQUEST, &format!("更新失败: {}", e))
        }
    }
}

/// 动态数据删除
pub async fn data_delete(
    State(state): State<AppState>,
    Extension(_auth_user): Extension<AuthUser>,
    Extension(_permissions): Extension<UserPermissions>,
    Path((model_code, id)): Path<(String, Uuid)>,
) -> Response {
    let (model, _fields) =
        match DataModelEngine::load_model_with_fields(&state.db, &model_code).await {
            Ok(mf) => mf,
            Err(e) => {
                warn!("加载数据模型失败: {} - {}", model_code, e);
                return error_response(StatusCode::NOT_FOUND, "数据模型不存在");
            }
        };

    if !model.is_active() {
        return error_response(StatusCode::FORBIDDEN, "数据模型已禁用");
    }

    if !model.enable_delete {
        return error_response(StatusCode::FORBIDDEN, "该模型不允许删除记录");
    }

    match DataModelEngine::delete(&state.db, &model, id).await {
        Ok(true) => {
            info!("动态数据删除成功: {} -> {}", model_code, id);
            success_response(serde_json::json!({"success": true}))
        }
        Ok(false) => error_response(StatusCode::NOT_FOUND, "记录不存在"),
        Err(e) => {
            warn!("动态数据删除失败: {} - {} - {}", model_code, id, e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "删除失败")
        }
    }
}
