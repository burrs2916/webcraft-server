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

/// 应用共享状态
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub db: DbPool,
    pub redis: RedisPool,
    pub jwt: JwtService,
    pub hooks: Arc<HookManager>,
    pub plugins: Arc<PluginManager>,
    pub version: &'static str,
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
            version: env!("CARGO_PKG_VERSION"),
        }
    }
}
