//! 响应缓存中间件
//!
//! 基于 Redis 的响应缓存，用于缓存 GET 请求的响应结果，减少数据库查询压力。
//!
//! 注意：这是一个简单实现，仅缓存 GET 请求。
//! 实际使用时应根据业务需要精细控制缓存策略。

use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Request, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use tracing::{debug, warn};

use crate::state::AppState;

/// 缓存配置
#[derive(Debug, Clone)]
pub struct CacheConfig {
    /// 是否启用缓存
    pub enabled: bool,
    /// 默认缓存过期时间（秒）
    pub ttl: u64,
    /// 缓存 key 前缀
    pub key_prefix: String,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ttl: 60,
            key_prefix: "cache:resp".to_string(),
        }
    }
}

/// 响应缓存中间件
///
/// 对 GET 请求进行缓存，缓存 key 由请求路径和查询参数组成。
pub async fn response_cache_middleware(
    request: Request<Body>,
    next: Next,
) -> Response {
    // 只缓存 GET 请求
    if request.method() != axum::http::Method::GET {
        return next.run(request).await;
    }

    // 获取 state
    let state = match request.extensions().get::<AppState>() {
        Some(s) => s.clone(),
        None => return next.run(request).await,
    };

    let config = CacheConfig::default();
    if !config.enabled {
        return next.run(request).await;
    }

    // 生成缓存 key
    let path = request.uri().path().to_string();
    let query = request.uri().query().unwrap_or("");
    let cache_key = format!("{}:{}?{}", config.key_prefix, path, query);

    // 尝试从缓存读取
    match get_cached_response(&state.redis, &cache_key).await {
        Ok(Some(cached)) => {
            debug!("缓存命中: {}", path);
            return cached;
        }
        Ok(None) => {
            debug!("缓存未命中: {}", path);
        }
        Err(e) => {
            warn!("读取缓存失败，跳过缓存: {}", e);
        }
    }

    // 执行请求
    let response = next.run(request).await;

    // 只缓存成功的响应
    if response.status().is_success() {
        // 异步写入缓存（不阻塞响应）
        let redis = state.redis.clone();
        let key = cache_key.clone();
        let ttl = config.ttl;
        let response_clone = clone_response(&response).await;

        if let Some(resp_bytes) = response_clone {
            tokio::spawn(async move {
                if let Err(e) = set_cached_response(&redis, &key, &resp_bytes, ttl).await {
                    warn!("写入缓存失败: {}", e);
                }
            });
        }
    }

    response
}

/// 获取缓存的响应
async fn get_cached_response(
    redis: &crate::cache::RedisPool,
    key: &str,
) -> anyhow::Result<Option<Response>> {
    match redis.get::<String>(key).await? {
        Some(json_str) => {
            let cached: CachedResponse = serde_json::from_str(&json_str)?;
            let mut response = Response::builder()
                .status(StatusCode::from_u16(cached.status).unwrap_or(StatusCode::OK))
                .body(Body::from(cached.body))?;

            // 恢复 headers
            for (k, v) in cached.headers {
                if let Ok(name) = axum::http::HeaderName::from_bytes(k.as_bytes()) {
                    if let Ok(val) = axum::http::HeaderValue::from_str(&v) {
                        response.headers_mut().insert(name, val);
                    }
                }
            }

            // 标记缓存命中
            response
                .headers_mut()
                .insert("X-Cache", "HIT".parse().unwrap());

            Ok(Some(response))
        }
        None => Ok(None),
    }
}

/// 写入缓存
async fn set_cached_response(
    redis: &crate::cache::RedisPool,
    key: &str,
    cached: &CachedResponse,
    ttl: u64,
) -> anyhow::Result<()> {
    let json_str = serde_json::to_string(cached)?;
    redis.set(key, &json_str).await?;
    redis.expire(key, ttl).await?;
    Ok(())
}

/// 克隆响应（用于缓存）
async fn clone_response(response: &Response) -> Option<CachedResponse> {
    let status = response.status().as_u16();

    // 收集 headers（排除 content-length 等可能变化的头）
    let mut headers: Vec<(String, String)> = Vec::new();
    for (name, value) = response.headers() {
        let name_str = name.as_str().to_lowercase();
        if name_str == "content-length" || name_str == "date" || name_str == "x-cache" {
            continue;
        }
        if let Ok(v) = value.to_str() {
            headers.push((name_str, v.to_string()));
        }
    }

    // 读取 body
    let body_bytes = match to_bytes(response.body(), usize::MAX).await {
        Ok(b) => b.to_vec(),
        Err(_) => return None,
    };

    let body = String::from_utf8(body_bytes).unwrap_or_default();

    Some(CachedResponse {
        status,
        headers,
        body,
    })
}

/// 缓存的响应结构
#[derive(Debug, serde::Serialize, serde::Deserialize)]
struct CachedResponse {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

// 让 HeaderMap 不报错 unused
#[allow(dead_code)]
fn _unused_headers(_h: HeaderMap) {}
