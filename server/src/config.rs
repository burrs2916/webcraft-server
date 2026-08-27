//! 服务配置加载
//!
//! 优先级：环境变量 > server.toml > 默认值
//! 环境变量使用 `WC_` 前缀，例如 `WC_SERVER_PORT=8080`

use serde::Deserialize;
use std::path::PathBuf;

/// 根配置
///
/// 各 section 均可省略（使用字段级默认值），空配置文件/无配置文件也能加载
#[derive(Debug, Clone, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub server: ServerConfig,
    #[serde(default)]
    pub database: DatabaseConfig,
    #[serde(default)]
    pub redis: RedisConfig,
    #[serde(default)]
    pub static_files: StaticConfig,
    #[serde(default)]
    pub jwt: JwtConfig,
    #[serde(default)]
    pub log: LogConfig,
}

/// HTTP 服务配置
#[derive(Debug, Clone, Deserialize)]
pub struct ServerConfig {
    /// 监听地址
    #[serde(default = "default_host")]
    pub host: String,
    /// 监听端口
    #[serde(default = "default_port")]
    pub port: u16,
    /// 工作目录（静态文件、插件等相对路径的基准）
    #[serde(default)]
    pub work_dir: PathBuf,
    /// 上传文件存储目录（相对 work_dir）
    #[serde(default = "default_upload_dir")]
    pub upload_dir: PathBuf,
    /// 上传文件 URL 前缀
    #[serde(default = "default_upload_url_prefix")]
    pub upload_url_prefix: String,
}

fn default_host() -> String {
    "127.0.0.1".to_string()
}

fn default_port() -> u16 {
    18080
}

fn default_upload_dir() -> PathBuf {
    PathBuf::from("uploads")
}

fn default_upload_url_prefix() -> String {
    "uploads".to_string()
}

/// 数据库配置
#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseConfig {
    /// 连接字符串
    #[serde(default = "default_db_url")]
    pub url: String,
    /// 最大连接数
    #[serde(default = "default_db_pool_size")]
    pub max_connections: u32,
    /// 最小连接数
    #[serde(default = "default_db_min_connections")]
    pub min_connections: u32,
    /// 连接超时（秒）
    #[serde(default = "default_db_timeout")]
    pub connect_timeout_secs: u64,
    /// 自动执行迁移
    #[serde(default = "default_true")]
    pub auto_migrate: bool,
}

fn default_db_url() -> String {
    "postgresql://postgres:postgres@localhost:5432/webcraft".to_string()
}

fn default_db_pool_size() -> u32 {
    10
}

fn default_db_min_connections() -> u32 {
    2
}

fn default_db_timeout() -> u64 {
    10
}

fn default_true() -> bool {
    true
}

/// Redis 配置
#[derive(Debug, Clone, Deserialize)]
pub struct RedisConfig {
    /// 连接地址
    #[serde(default = "default_redis_url")]
    pub url: String,
    /// 最大连接数
    #[serde(default = "default_redis_pool_size")]
    pub max_connections: u32,
}

fn default_redis_url() -> String {
    "redis://127.0.0.1:6379/0".to_string()
}

fn default_redis_pool_size() -> u32 {
    20
}

/// 静态文件配置
#[derive(Debug, Clone, Deserialize)]
pub struct StaticConfig {
    /// 静态文件目录（相对 work_dir）
    #[serde(default = "default_static_dir")]
    pub dir: PathBuf,
    /// 是否启用 SPA fallback（所有未匹配路径返回 index.html）
    #[serde(default)]
    pub spa_fallback: bool,
    /// 缓存最大年龄（秒），0 表示不缓存
    #[serde(default = "default_cache_max_age")]
    pub cache_max_age_secs: u64,
}

fn default_static_dir() -> PathBuf {
    PathBuf::from("dist")
}

fn default_cache_max_age() -> u64 {
    3600
}

/// JWT 配置
#[derive(Debug, Clone, Deserialize)]
pub struct JwtConfig {
    /// 密钥
    #[serde(default = "default_jwt_secret")]
    pub secret: String,
    /// 访问 Token 过期时间（分钟）
    #[serde(default = "default_access_token_expire")]
    pub access_token_expire_minutes: u64,
    /// 刷新 Token 过期时间（天）
    #[serde(default = "default_refresh_token_expire")]
    pub refresh_token_expire_days: u64,
    /// Token 前缀
    #[serde(default = "default_token_prefix")]
    pub token_prefix: String,
}

fn default_jwt_secret() -> String {
    "webcraft-secret-key-please-change-in-production".to_string()
}

fn default_access_token_expire() -> u64 {
    120 // 2 小时
}

fn default_refresh_token_expire() -> u64 {
    7 // 7 天
}

fn default_token_prefix() -> String {
    "Bearer".to_string()
}

/// 日志配置
#[derive(Debug, Clone, Deserialize)]
pub struct LogConfig {
    /// 日志级别：trace / debug / info / warn / error
    #[serde(default = "default_log_level")]
    pub level: String,
    /// 是否输出 JSON 格式
    #[serde(default)]
    pub json_format: bool,
}

fn default_log_level() -> String {
    "info".to_string()
}

// 各 section 所有字段都有 serde default，空 TOML 反序列化即得默认值，
// 以此实现 Default 供 AppConfig 的 #[serde(default)] 使用
macro_rules! impl_default_via_toml {
    ($($t:ty),* $(,)?) => {
        $(
            impl Default for $t {
                fn default() -> Self {
                    toml::from_str("").expect("所有字段均有 serde 默认值")
                }
            }
        )*
    };
}

impl_default_via_toml!(
    ServerConfig,
    DatabaseConfig,
    RedisConfig,
    StaticConfig,
    JwtConfig,
    LogConfig,
);

impl AppConfig {
    /// 从配置文件加载，环境变量会覆盖配置文件中的值
    pub fn load(config_path: Option<&str>) -> anyhow::Result<Self> {
        // 尝试加载 .env（开发环境用）
        let _ = dotenvy::dotenv();

        // 优先使用指定的配置文件路径
        let path = if let Some(p) = config_path {
            PathBuf::from(p)
        } else {
            // 默认从环境变量读取，再 fallback 到 server.toml
            std::env::var("WC_CONFIG_PATH")
                .map(PathBuf::from)
                .unwrap_or_else(|_| PathBuf::from("server.toml"))
        };

        let mut config: AppConfig = if path.exists() {
            let content = std::fs::read_to_string(&path)?;
            toml::from_str(&content)?
        } else {
            // 配置文件不存在，使用默认值（各 section 均有默认值，空 TOML 可反序列化）
            toml::from_str("")?
        };

        // 环境变量覆盖
        Self::apply_env_overrides(&mut config);

        // 如果 work_dir 为空，使用配置文件所在目录
        if config.server.work_dir.as_os_str().is_empty() {
            config.server.work_dir = path
                .parent()
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."));
        }

        Ok(config)
    }

    /// 环境变量覆盖
    fn apply_env_overrides(cfg: &mut AppConfig) {
        // Server
        if let Ok(v) = std::env::var("WC_SERVER_HOST") {
            cfg.server.host = v;
        }
        if let Ok(v) = std::env::var("WC_SERVER_PORT") {
            if let Ok(p) = v.parse::<u16>() {
                cfg.server.port = p;
            }
        }
        if let Ok(v) = std::env::var("WC_SERVER_WORK_DIR") {
            cfg.server.work_dir = PathBuf::from(v);
        }

        // Database
        if let Ok(v) = std::env::var("WC_DATABASE_URL") {
            cfg.database.url = v;
        }
        if let Ok(v) = std::env::var("WC_DATABASE_MAX_CONNECTIONS") {
            if let Ok(n) = v.parse::<u32>() {
                cfg.database.max_connections = n;
            }
        }

        // Redis
        if let Ok(v) = std::env::var("WC_REDIS_URL") {
            cfg.redis.url = v;
        }
        if let Ok(v) = std::env::var("WC_REDIS_MAX_CONNECTIONS") {
            if let Ok(n) = v.parse::<u32>() {
                cfg.redis.max_connections = n;
            }
        }

        // Static
        if let Ok(v) = std::env::var("WC_STATIC_DIR") {
            cfg.static_files.dir = PathBuf::from(v);
        }

        // JWT
        if let Ok(v) = std::env::var("WC_JWT_SECRET") {
            cfg.jwt.secret = v;
        }
        if let Ok(v) = std::env::var("WC_JWT_ACCESS_EXPIRE_MINUTES") {
            if let Ok(n) = v.parse::<u64>() {
                cfg.jwt.access_token_expire_minutes = n;
            }
        }
        if let Ok(v) = std::env::var("WC_JWT_REFRESH_EXPIRE_DAYS") {
            if let Ok(n) = v.parse::<u64>() {
                cfg.jwt.refresh_token_expire_days = n;
            }
        }

        // Log
        if let Ok(v) = std::env::var("WC_LOG_LEVEL") {
            cfg.log.level = v;
        }
        if let Ok(v) = std::env::var("WC_LOG_JSON") {
            cfg.log.json_format = v == "1" || v.eq_ignore_ascii_case("true");
        }
    }
}

impl Default for AppConfig {
    fn default() -> Self {
        toml::from_str("").expect("默认值反序列化失败")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.server.port, 18080);
        assert_eq!(cfg.server.host, "127.0.0.1");
        assert!(cfg.database.url.contains("postgres"));
        assert!(cfg.redis.url.contains("redis"));
    }
}
