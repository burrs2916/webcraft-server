//! 健康检查 Handler
//!
//! 提供 /healthz 端点，返回服务状态、版本号、数据库和 Redis 连接状态。

use axum::extract::State;
use axum::Json;
use serde::Serialize;

use crate::state::AppState;

/// 健康检查响应
#[derive(Serialize)]
pub struct HealthResponse {
    pub status: &'static str,
    pub version: &'static str,
    /// git commit 短哈希（供运维端比对远程运行的精确构建版本）
    pub commit: &'static str,
    /// 构建时间（UTC RFC3339）
    pub build_time: &'static str,
    /// 就绪标志：true 表示迁移与种子初始化均成功，可对外提供服务
    pub ready: bool,
    pub database: String,
    pub redis: String,
    pub timestamp: String,
}

/// health.check handler
pub async fn check(State(state): State<AppState>) -> Json<HealthResponse> {
    // 检查数据库连接
    let db_status = match state.db.ping().await {
        Ok(_) => "ok".to_string(),
        Err(e) => format!("error: {}", e),
    };

    // 检查 Redis 连接
    let redis_status = if state.redis.ping().await {
        "ok".to_string()
    } else {
        "error".to_string()
    };

    let status = if db_status == "ok" && redis_status == "ok" {
        "healthy"
    } else {
        "degraded"
    };

    Json(HealthResponse {
        status,
        version: state.version.version,
        commit: state.version.commit,
        build_time: state.version.build_time,
        ready: state.ready,
        database: db_status,
        redis: redis_status,
        timestamp: chrono::Utc::now().to_rfc3339(),
    })
}
