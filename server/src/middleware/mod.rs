//! HTTP 中间件层
//!
//! 统一管理所有中间件的构建和配置。

use axum::http::Method;
use tower_http::cors::{Any, CorsLayer};
use tower_http::compression::CompressionLayer;
use tower_http::trace::TraceLayer;
use tower_http::request_id::{MakeRequestUuid, SetRequestIdLayer};
use tower_http::catch_panic::CatchPanicLayer;

pub mod auth;
pub mod permission;
pub mod rate_limit;

/// 构建 CORS 中间件
///
/// M1 阶段默认允许所有来源（开发友好），后续通过数据库配置精细化控制。
pub fn cors_layer() -> CorsLayer {
    CorsLayer::new()
        .allow_origin(Any)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::PATCH,
            Method::OPTIONS,
        ])
        .allow_headers(Any)
        .expose_headers(Any)
        .max_age(std::time::Duration::from_secs(3600))
}

/// 构建请求追踪中间件
pub fn trace_layer() -> TraceLayer<
    tower_http::trace::HttpMakeClassifier,
> {
    TraceLayer::new_for_http()
}

/// 构建请求 ID 中间件（为每个请求生成 UUID）
pub fn request_id_layer() -> SetRequestIdLayer<MakeRequestUuid> {
    SetRequestIdLayer::x_request_id(MakeRequestUuid)
}

/// 构建压缩中间件（gzip + brotli）
pub fn compression_layer() -> CompressionLayer {
    CompressionLayer::new()
        .gzip(true)
        .br(true)
        .no_deflate()
        .no_zstd()
        .quality(tower_http::compression::CompressionLevel::Default)
}

/// 构建 panic 捕获中间件（防止单个请求挂掉整个服务）
pub fn catch_panic_layer() -> CatchPanicLayer<tower_http::catch_panic::DefaultResponseForPanic> {
    CatchPanicLayer::new()
}
