//! 静态文件服务 Handler
//!
//! 托管站点静态资源（SSG 产物），支持 SPA fallback 和缓存头。

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::state::AppState;

/// static.serve handler — 提供静态文件
///
/// 支持 SPA fallback：如果请求的文件不存在，返回 index.html
pub async fn serve(
    State(state): State<AppState>,
    Path(path): Path<String>,
    headers: HeaderMap,
) -> Response<Body> {
    let work_dir = &state.config.server.work_dir;
    let static_dir = &state.config.static_files.dir;
    let full_dir = work_dir.join(static_dir);

    // 处理根路径
    let requested = if path.is_empty() || path == "/" {
        full_dir.join("index.html")
    } else {
        full_dir.join(&path)
    };

    // 安全检查：规范化并防止路径穿越
    let file_path = match safe_resolve(&full_dir, &requested) {
        Some(p) => p,
        None => return not_found(),
    };

    // 目录 → 尝试 index.html
    if file_path.is_dir() {
        let index_path = file_path.join("index.html");
        if index_path.is_file() {
            return serve_file_inner(
                &index_path,
                state.config.static_files.cache_max_age_secs,
                &headers,
            )
            .await;
        }
        return spa_fallback_response(&full_dir, state.config.static_files.spa_fallback, &headers)
            .await;
    }

    if !file_path.is_file() {
        return spa_fallback_response(&full_dir, state.config.static_files.spa_fallback, &headers)
            .await;
    }

    serve_file_inner(
        &file_path,
        state.config.static_files.cache_max_age_secs,
        &headers,
    )
    .await
}

/// 安全地解析路径，防止路径穿越攻击
fn safe_resolve(
    base_dir: &std::path::Path,
    requested: &std::path::Path,
) -> Option<std::path::PathBuf> {
    let base = base_dir.canonicalize().ok()?;

    // 对于不存在的路径，逐段检查是否有穿越
    let mut current = base.clone();
    for component in requested.components() {
        use std::path::Component;
        match component {
            Component::ParentDir => {
                // 不允许回退到 base 之外
                if !current.pop() || current == base.parent().unwrap_or(&base) {
                    return None;
                }
            }
            Component::Normal(seg) => {
                current.push(seg);
            }
            Component::RootDir | Component::Prefix(_) => {
                // 绝对路径或前缀，拒绝
                return None;
            }
            Component::CurDir => {}
        }
    }

    // 如果文件存在，用 canonicalize 验证
    if current.exists() {
        let canon = current.canonicalize().ok()?;
        if canon.starts_with(&base) {
            Some(canon)
        } else {
            None
        }
    } else {
        // 文件不存在，但路径是安全的（没有穿越）
        Some(current)
    }
}

/// 实际提供文件服务
async fn serve_file_inner(
    path: &std::path::Path,
    cache_max_age: u64,
    headers: &HeaderMap,
) -> Response<Body> {
    // 生成 ETag
    let etag = match generate_etag(path) {
        Some(etag) => etag,
        None => return not_found(),
    };

    // 检查 If-None-Match
    if let Some(inm) = headers.get(header::IF_NONE_MATCH) {
        if inm.to_str().unwrap_or("") == etag {
            return (StatusCode::NOT_MODIFIED, [(header::ETAG, etag)]).into_response();
        }
    }

    // 读取文件
    let content = match tokio::fs::read(path).await {
        Ok(c) => c,
        Err(_) => return not_found(),
    };

    // 判断 content-type
    let content_type = guess_content_type(path);

    let mut response = Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::ETAG, etag)
        .header(header::CONTENT_LENGTH, content.len().to_string());

    // 添加缓存头
    if cache_max_age > 0 {
        response = response.header(
            header::CACHE_CONTROL,
            format!("public, max-age={}", cache_max_age),
        );
    }

    response
        .body(Body::from(content))
        .unwrap_or_else(|_| not_found())
}

/// SPA fallback 响应
async fn spa_fallback_response(
    dir: &std::path::Path,
    enabled: bool,
    headers: &HeaderMap,
) -> Response<Body> {
    if enabled {
        let index_path = dir.join("index.html");
        if index_path.is_file() {
            return serve_file_inner(&index_path, 0, headers).await;
        }
    }
    not_found()
}

/// 404 响应
fn not_found() -> Response<Body> {
    (
        StatusCode::NOT_FOUND,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "404 Not Found",
    )
        .into_response()
}

/// 根据文件扩展名猜测 content-type
fn guess_content_type(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("html") | Some("htm") => "text/html; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("js") | Some("mjs") => "application/javascript; charset=utf-8",
        Some("json") => "application/json; charset=utf-8",
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("webp") => "image/webp",
        Some("ico") => "image/x-icon",
        Some("woff") => "font/woff",
        Some("woff2") => "font/woff2",
        Some("ttf") => "font/ttf",
        Some("otf") => "font/otf",
        Some("txt") => "text/plain; charset=utf-8",
        Some("xml") => "application/xml; charset=utf-8",
        Some("pdf") => "application/pdf",
        Some("zip") => "application/zip",
        _ => "application/octet-stream",
    }
}

/// 生成简易 ETag（基于文件修改时间和大小）
fn generate_etag(path: &std::path::Path) -> Option<String> {
    let meta = std::fs::metadata(path).ok()?;
    let modified = meta.modified().ok()?;
    let size = meta.len();
    let dur = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(format!("\"{}-{}\"", dur.as_secs(), size))
}
