//! API 限流中间件
//!
//! 基于 Redis ZSET 的滑动窗口限流算法，支持按 IP 维度限流。

use axum::body::Body;
use axum::http::{HeaderMap, Request, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use tracing::warn;

use crate::state::AppState;

/// 限流配置
#[derive(Debug, Clone)]
pub struct RateLimitConfig {
    /// 时间窗口（秒）
    pub window_secs: u64,
    /// 窗口内最大请求数
    pub max_requests: u64,
    /// 限流 key 前缀
    pub key_prefix: String,
}

impl Default for RateLimitConfig {
    fn default() -> Self {
        Self {
            window_secs: 60,
            max_requests: 100,
            key_prefix: "rate_limit".to_string(),
        }
    }
}

/// 限流中间件（axum from_fn_with_state 风格）
pub async fn rate_limit_middleware(
    headers: HeaderMap,
    axum::extract::State(state): axum::extract::State<AppState>,
    request: Request<Body>,
    next: Next,
) -> Result<Response, StatusCode> {
    let config = RateLimitConfig::default();

    // 获取客户端 IP
    let client_ip = get_client_ip(&headers);
    let key = format!("{}:ip:{}", config.key_prefix, client_ip);

    // 检查限流
    match check_rate_limit(&state.redis, &key, &config).await {
        Ok(true) => {
            Ok(next.run(request).await)
        }
        Ok(false) => {
            warn!("请求被限流: {}", client_ip);
            Err(StatusCode::TOO_MANY_REQUESTS)
        }
        Err(e) => {
            // Redis 出错时放行，避免影响服务可用性
            warn!("限流检查失败，放行请求: {}", e);
            Ok(next.run(request).await)
        }
    }
}

/// 检查是否超过限流（滑动窗口算法）
async fn check_rate_limit(
    redis: &crate::cache::RedisPool,
    key: &str,
    config: &RateLimitConfig,
) -> anyhow::Result<bool> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;

    let window_start = now - config.window_secs * 1000;

    // 1. 移除窗口外的记录
    let _ = redis.zremrangebyscore(key, 0.0, window_start as f64).await?;

    // 2. 统计当前窗口内的请求数
    let count = redis.zcard(key).await?;

    if count >= config.max_requests {
        return Ok(false);
    }

    // 3. 添加当前请求记录
    use rand::Rng;
    let mut rng = rand::thread_rng();
    let member = format!("req_{}_{}", now, rng.gen::<u32>());
    redis.zadd(key, &member, now as f64).await?;

    // 4. 设置过期时间（窗口的 2 倍，避免残留）
    redis.expire(key, config.window_secs * 2).await?;

    Ok(true)
}

/// 获取客户端 IP
fn get_client_ip(headers: &HeaderMap) -> String {
    // 优先从 X-Forwarded-For 获取
    if let Some(ff) = headers.get("x-forwarded-for") {
        if let Ok(s) = ff.to_str() {
            if let Some(ip) = s.split(',').next() {
                return ip.trim().to_string();
            }
        }
    }

    // 其次从 X-Real-IP 获取
    if let Some(ri) = headers.get("x-real-ip") {
        if let Ok(s) = ri.to_str() {
            return s.trim().to_string();
        }
    }

    "unknown".to_string()
}
