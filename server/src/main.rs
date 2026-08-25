//! webcraft-server 入口
//!
//! 启动流程：
//! 1. 加载配置
//! 2. 初始化日志
//! 3. 连接数据库 + 执行迁移
//! 4. 连接 Redis
//! 5. 构建应用状态
//! 6. 加载动态路由
//! 7. 注册中间件
//! 8. 启动 HTTP 服务

use std::net::SocketAddr;
use std::path::PathBuf;

use axum::Router;
use clap::Parser;
use tokio::net::TcpListener;
use tracing::{error, info, warn};
use tracing_subscriber::{fmt, EnvFilter};

mod cache;
mod config;
mod db;
mod engine;
mod handlers;
mod middleware;
mod models;
mod plugins;
mod repositories;
mod router;
mod state;
mod utils;

use config::AppConfig;
use state::AppState;

/// webcraft-server - 可动态配置的后端引擎
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Cli {
    /// 配置文件路径
    #[arg(short, long, value_name = "FILE")]
    config: Option<PathBuf>,

    /// 工作目录
    #[arg(short, long, value_name = "DIR")]
    work_dir: Option<PathBuf>,
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    // 加载配置
    let config_path = cli
        .config
        .as_deref()
        .map(|p| p.to_string_lossy().to_string());
    let mut config = match AppConfig::load(config_path.as_deref()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("加载配置失败: {}", e);
            std::process::exit(1);
        }
    };

    // 命令行 work_dir 覆盖配置文件
    if let Some(wd) = cli.work_dir {
        config.server.work_dir = wd;
    }

    // 初始化日志
    init_logging(&config.log.level, config.log.json_format);

    info!("========================================");
    info!("  webcraft-server v{}", env!("CARGO_PKG_VERSION"));
    info!("========================================");
    info!("监听地址: {}:{}", config.server.host, config.server.port);
    info!("工作目录: {}", config.server.work_dir.display());
    info!("数据库: {}", mask_db_url(&config.database.url));
    info!("Redis: {}", mask_redis_url(&config.redis.url));

    // 连接数据库
    info!("正在连接数据库...");
    let db_pool = match db::DbPool::new(&config.database).await {
        Ok(pool) => {
            info!("数据库连接成功");
            pool
        }
        Err(e) => {
            error!("数据库连接失败: {}", e);
            std::process::exit(1);
        }
    };

    // 执行数据库迁移
    if config.database.auto_migrate {
        info!("正在执行数据库迁移...");
        match db::migration::run_migrations(db_pool.get(), &config.database.url).await {
            Ok(_) => {
                info!("数据库迁移完成");
            }
            Err(e) => {
                error!("数据库迁移失败: {}", e);
                error!("服务将在未完成迁移的状态下启动，部分功能可能不可用");
            }
        }
    }

    // 初始化种子数据
    if config.database.auto_migrate {
        info!("正在初始化系统种子数据...");
        match db::seeder::SystemSeeder::seed(&db_pool).await {
            Ok(_) => {
                info!("系统种子数据初始化完成");
            }
            Err(e) => {
                warn!("系统种子数据初始化失败: {}", e);
            }
        }
    }

    // 连接 Redis
    info!("正在连接 Redis...");
    let redis_pool = match cache::RedisPool::new(&config.redis).await {
        Ok(pool) => {
            if pool.ping().await {
                info!("Redis 连接成功");
            } else {
                error!("Redis 连接失败（ping 无响应）");
                error!("服务将继续启动，但依赖 Redis 的功能将不可用");
            }
            pool
        }
        Err(e) => {
            error!("Redis 连接失败: {}", e);
            error!("服务将继续启动，但依赖 Redis 的功能将不可用");
            // 即使失败也创建一个池对象（后续会自动重试）
            cache::RedisPool::new(&config.redis)
                .await
                .unwrap_or_else(|_| {
                    // 再次失败就退出
                    error!("无法创建 Redis 连接池，退出");
                    std::process::exit(1);
                })
        }
    };

    // 构建应用状态
    let state = AppState::new(config.clone(), db_pool, redis_pool);

    // 构建动态路由
    info!("正在加载动态路由...");
    let app_router = router::RouteLoader::build_router(&state).await;

    // 注册中间件
    let app_with_state = build_middleware(app_router);

    // 提供状态，将 Router<AppState> 转换为 Router<()>
    let app = app_with_state.with_state(state.clone());

    // 启动 HTTP 服务
    let addr: SocketAddr = format!("{}:{}", config.server.host, config.server.port)
        .parse()
        .expect("无效的监听地址");

    info!("服务启动中，监听 {}", addr);

    let listener = match TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            error!("绑定端口失败: {}", e);
            std::process::exit(1);
        }
    };

    info!("🚀 服务已启动: http://{}", addr);
    info!("健康检查: http://{}/healthz", addr);
    info!("按 Ctrl+C 停止服务");

    // 启动服务
    match axum::serve(listener, app).await {
        Ok(_) => {
            info!("服务已停止");
        }
        Err(e) => {
            error!("服务异常停止: {}", e);
            std::process::exit(1);
        }
    }
}

/// 初始化日志
fn init_logging(level: &str, json_format: bool) {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(level));

    if json_format {
        fmt()
            .json()
            .with_env_filter(filter)
            .with_target(true)
            .init();
    } else {
        fmt()
            .with_env_filter(filter)
            .with_target(false)
            .compact()
            .init();
    }
}

/// 构建中间件栈
fn build_middleware(app: Router<AppState>) -> Router<AppState> {
    use tower::ServiceBuilder;

    let middleware_stack = ServiceBuilder::new()
        .layer(middleware::catch_panic_layer())
        .layer(middleware::request_id_layer())
        .layer(middleware::trace_layer())
        .layer(middleware::compression_layer())
        .layer(middleware::cors_layer());

    app.layer(middleware_stack)
}

/// 脱敏数据库连接字符串（日志用）
fn mask_db_url(url: &str) -> String {
    if let Some(pos) = url.find('@') {
        if let Some(user_pos) = url.find("://") {
            let prefix = &url[..=user_pos + 2];
            let rest = &url[pos..];
            format!("{}***{}", prefix, rest)
        } else {
            url.to_string()
        }
    } else {
        url.to_string()
    }
}

/// 脱敏 Redis 连接字符串（日志用）
fn mask_redis_url(url: &str) -> String {
    mask_db_url(url)
}
