//! 应用状态
//!
//! 所有 handler 通过 `State<AppState>` 访问共享资源。

use std::sync::Arc;

use crate::cache::RedisPool;
use crate::config::AppConfig;
use crate::db::DbPool;
use crate::engine::hook::HookManager;
use crate::plugins::PluginManager;
use crate::utils::jwt::JwtService;

/// 版本溯源信息：供运维端 `GET /healthz` 判断远程运行的是哪个构建版本
#[derive(Clone, Debug)]
pub struct VersionInfo {
    /// 语义版本号（Cargo.toml 的 version）
    pub version: &'static str,
    /// git commit 短哈希（构建时由 build.rs 注入）
    pub commit: &'static str,
    /// 构建时间（UTC RFC3339，构建时由 build.rs 注入）
    pub build_time: &'static str,
}

/// 应用共享状态
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: DbPool,
    pub redis: RedisPool,
    pub jwt: JwtService,
    pub hooks: Arc<HookManager>,
    pub plugins: Arc<PluginManager>,
    /// 版本溯源信息
    pub version: VersionInfo,
    /// 就绪标志：迁移成功且种子初始化完成时为 true；
    /// 迁移失败时仍为 false，供运维端区分「活着」与「可用」
    pub ready: bool,
}

impl AppState {
    pub fn new(config: AppConfig, db: DbPool, redis: RedisPool) -> Self {
        let jwt = JwtService::new(&config.jwt);
        let hooks = Arc::new(HookManager::new());
        let plugins = Arc::new(PluginManager::new());

        Self {
            config: Arc::new(config),
            db,
            redis,
            jwt,
            hooks,
            plugins,
            version: VersionInfo {
                version: env!("CARGO_PKG_VERSION"),
                commit: env!("BUILD_COMMIT"),
                build_time: env!("BUILD_TIME"),
            },
            ready: false,
        }
    }
}
