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
    /// 子命令（不提供则正常启动服务）
    #[command(subcommand)]
    command: Option<Command>,

    /// 配置文件路径
    #[arg(short, long, value_name = "FILE")]
    config: Option<PathBuf>,

    /// 工作目录
    #[arg(short, long, value_name = "DIR")]
    work_dir: Option<PathBuf>,
}

/// 子命令
#[derive(clap::Subcommand, Debug)]
enum Command {
    /// 执行数据库迁移后退出（不启动 HTTP 服务）
    Migrate {
        /// 配置文件路径
        config: PathBuf,
    },
}

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    // migrate 子命令：仅执行迁移后退出，供部署流水线显式调用
    if let Some(Command::Migrate { config }) = &cli.command {
        let cfg = match AppConfig::load(Some(&config.to_string_lossy())) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("加载配置失败: {}", e);
                std::process::exit(1);
            }
        };
        init_logging(&cfg.log.level, cfg.log.json_format);
        info!("========================================");
        info!("  webcraft-server migrate v{}", env!("CARGO_PKG_VERSION"));
        info!("========================================");
        info!("数据库: {}", mask_db_url(&cfg.database.url));

        let db_pool = match db::DbPool::new(&cfg.database).await {
            Ok(pool) => pool,
            Err(e) => {
                error!("数据库连接失败: {}", e);
                std::process::exit(1);
            }
        };
        match db::migration::run_migrations(db_pool.get(), &cfg.database.url).await {
            Ok(_) => {
                info!("数据库迁移完成");
                std::process::exit(0);
            }
            Err(e) => {
                error!("数据库迁移失败: {}", e);
                std::process::exit(1);
            }
        }
    }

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

    // 连接 Redis（惰性建连：Redis 不可用时服务仍能启动，操作时自动重连）
    info!("正在初始化 Redis 连接池...");
    let redis_pool = match cache::RedisPool::new(&config.redis).await {
        Ok(pool) => {
            if pool.ping().await {
                info!("Redis 连接成功");
            } else {
                warn!("Redis 连接失败（ping 无响应），依赖 Redis 的功能暂不可用，将自动重连");
            }
            pool
        }
        Err(e) => {
            // 仅 URL 非法等配置错误才会走到这里
            error!("Redis 连接池创建失败（配置错误）: {}", e);
            std::process::exit(1);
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

    // 启动服务（SIGTERM/SIGINT 触发优雅关闭，让在途请求处理完再退出）
    match axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
    {
        Ok(_) => {
            info!("服务已停止");
        }
        Err(e) => {
            error!("服务异常停止: {}", e);
            std::process::exit(1);
        }
    }
}

/// 等待停止信号（systemd stop 发送 SIGTERM，Ctrl+C 发送 SIGINT）
async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(_) => std::future::pending::<()>().await,
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    info!("收到停止信号，正在优雅关闭...");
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
