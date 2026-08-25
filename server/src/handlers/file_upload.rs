//! 文件上传 Handler
//!
//! 提供文件上传、下载、删除等接口。

use axum::body::Bytes;
use axum::extract::{Extension, Multipart, Path, Query, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;
use tracing::{info, warn};
use uuid::Uuid;

use crate::engine::storage::StorageEngine;
use crate::middleware::auth::AuthUser;
use crate::middleware::permission::UserPermissions;
use crate::models::file_model::{FileEntity, FileQuery, FileUploadResponse};
use crate::repositories::file_repo::FileRepository;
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
        return Err(error_response(StatusCode::FORBIDDEN, "需要超级管理员权限"));
    }
    Ok(())
}

/// 允许的文件扩展名
const ALLOWED_EXTENSIONS: &[&str] = &[
    // 图片
    "jpg", "jpeg", "png", "gif", "webp", "svg", "bmp", // 文档
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "md", "csv", // 压缩包
    "zip", "rar", "7z", "tar", "gz", // 其他
    "json", "xml",
];

/// 最大文件大小（MB）
const MAX_FILE_SIZE_MB: u64 = 50;

// ==================== 文件上传接口 ====================

/// 上传文件（multipart/form-data）
pub async fn upload_file(
    State(state): State<AppState>,
    Extension(auth_user): Extension<AuthUser>,
    mut multipart: Multipart,
) -> Response {
    // 获取存储引擎配置
    let storage = StorageEngine::new(
        &state.config.server.upload_dir,
        &format!("/{}", state.config.server.upload_url_prefix),
    );

    let mut file_data: Option<Vec<u8>> = None;
    let mut file_name = String::new();
    let mut file_mime: Option<String> = None;

    // 解析 multipart
    while let Ok(Some(field)) = multipart.next_field().await {
        let name = match field.name() {
            Some(n) => n.to_string(),
            None => continue,
        };

        if name == "file" {
            file_name = field.file_name().unwrap_or("file").to_string();
            file_mime = field.content_type().map(|m| m.to_string());
            match field.bytes().await {
                Ok(bytes) => file_data = Some(bytes.to_vec()),
                Err(e) => {
                    warn!("读取上传文件失败: {}", e);
                    return error_response(StatusCode::BAD_REQUEST, "文件读取失败");
                }
            }
            break;
        }
    }

    let data = match file_data {
        Some(d) => d,
        None => return error_response(StatusCode::BAD_REQUEST, "未找到文件字段 'file'"),
    };

    // 检查文件大小
    if !StorageEngine::check_size(data.len() as u64, MAX_FILE_SIZE_MB) {
        return error_response(
            StatusCode::BAD_REQUEST,
            &format!("文件大小超过限制，最大 {}MB", MAX_FILE_SIZE_MB),
        );
    }

    // 检查文件扩展名
    if !StorageEngine::is_allowed_extension(&file_name, ALLOWED_EXTENSIONS) {
        return error_response(StatusCode::BAD_REQUEST, "不支持的文件类型");
    }

    // 计算 MD5
    let md5 = StorageEngine::md5(&data);

    // 检查是否已存在相同文件（秒传）
    if let Ok(Some(existing)) = FileRepository::find_by_md5(&state.db, &md5).await {
        // 文件已存在，直接返回
        let response = FileUploadResponse {
            id: existing.id,
            name: file_name.clone(),
            url: existing.url.unwrap_or_default(),
            size: existing.size,
            mime_type: existing.mime_type.clone(),
        };
        info!("文件秒传: {} (md5: {})", file_name, md5);
        return success_response(response);
    }

    // 保存文件
    let (storage_name, relative_path, size) = match storage.save_local(&file_name, &data).await {
        Ok(r) => r,
        Err(e) => {
            warn!("保存文件失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "文件保存失败");
        }
    };

    // 生成访问 URL
    let url = storage.public_url(&relative_path);

    // 获取扩展名
    let ext = std::path::Path::new(&file_name)
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase());

    // 创建文件记录
    let file = match FileRepository::create(
        &state.db,
        &file_name,
        &storage_name,
        &relative_path,
        size,
        file_mime.as_deref(),
        ext.as_deref(),
        Some(&md5),
        "local",
        Some(&url),
        Some(auth_user.user_id),
        Some(&auth_user.username),
    )
    .await
    {
        Ok(f) => f,
        Err(e) => {
            warn!("创建文件记录失败: {}", e);
            // 删除已保存的文件
            let _ = storage.delete_local(&relative_path).await;
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "文件上传失败");
        }
    };

    info!("文件上传成功: {} ({})", file_name, relative_path);

    success_response(FileUploadResponse {
        id: file.id,
        name: file.name,
        url: file.url.unwrap_or_default(),
        size: file.size,
        mime_type: file.mime_type,
    })
}

/// 获取文件列表（管理员）
pub async fn list_files(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Query(query): Query<FileQuery>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    let page = query.page.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(20);
    let page_size = page_size.min(100);

    match FileRepository::list(
        &state.db,
        page,
        page_size,
        query.keyword.as_deref(),
        query.uploader_id,
        query.storage_type.as_deref(),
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
            warn!("获取文件列表失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取文件列表失败")
        }
    }
}

/// 获取文件详情
pub async fn get_file(
    State(state): State<AppState>,
    Extension(_auth_user): Extension<AuthUser>,
    Path(id): Path<Uuid>,
) -> Response {
    match FileRepository::find_by_id(&state.db, id).await {
        Ok(Some(file)) => success_response(file),
        Ok(None) => error_response(StatusCode::NOT_FOUND, "文件不存在"),
        Err(e) => {
            warn!("获取文件失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取文件失败")
        }
    }
}

/// 删除文件（管理员）
pub async fn delete_file(
    State(state): State<AppState>,
    Extension(permissions): Extension<UserPermissions>,
    Path(id): Path<Uuid>,
) -> Response {
    if let Err(e) = require_super_admin(&permissions) {
        return e;
    }

    // 获取文件信息
    let file = match FileRepository::find_by_id(&state.db, id).await {
        Ok(Some(f)) => f,
        Ok(None) => return error_response(StatusCode::NOT_FOUND, "文件不存在"),
        Err(e) => {
            warn!("获取文件失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取文件失败");
        }
    };

    // 删除数据库记录
    match FileRepository::delete(&state.db, id).await {
        Ok(true) => {
            // 异步删除物理文件
            let storage = StorageEngine::new(
                &state.config.server.upload_dir,
                &format!("/{}", state.config.server.upload_url_prefix),
            );
            let path = file.path.clone();
            tokio::spawn(async move {
                let _ = storage.delete_local(&path).await;
            });

            info!("文件删除成功: {}", id);
            success_response(serde_json::json!({"success": true}))
        }
        Ok(false) => error_response(StatusCode::NOT_FOUND, "文件不存在"),
        Err(e) => {
            warn!("删除文件失败: {}", e);
            error_response(StatusCode::INTERNAL_SERVER_ERROR, "删除文件失败")
        }
    }
}

/// 下载文件（通过文件 ID）
pub async fn download_file(
    State(state): State<AppState>,
    Extension(_auth_user): Extension<AuthUser>,
    Path(id): Path<Uuid>,
) -> Response {
    let file = match FileRepository::find_by_id(&state.db, id).await {
        Ok(Some(f)) => f,
        Ok(None) => return error_response(StatusCode::NOT_FOUND, "文件不存在"),
        Err(e) => {
            warn!("获取文件失败: {}", e);
            return error_response(StatusCode::INTERNAL_SERVER_ERROR, "获取文件失败");
        }
    };

    let storage = StorageEngine::new(
        &state.config.server.upload_dir,
        &format!("/{}", state.config.server.upload_url_prefix),
    );

    match storage.read_local(&file.path).await {
        Ok(data) => {
            let mime = file
                .mime_type
                .clone()
                .unwrap_or_else(|| "application/octet-stream".to_string());
            let disposition = format!("attachment; filename=\"{}\"", file.name);

            (
                StatusCode::OK,
                [
                    (header::CONTENT_TYPE, mime.as_str()),
                    (header::CONTENT_DISPOSITION, &disposition),
                ],
                Bytes::from(data),
            )
                .into_response()
        }
        Err(e) => {
            warn!("读取文件失败: {}", e);
            error_response(StatusCode::NOT_FOUND, "文件不存在")
        }
    }
}
