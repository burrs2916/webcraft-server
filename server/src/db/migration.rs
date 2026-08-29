//! 数据库迁移
//!
//! 轻量级迁移执行器，迁移 SQL 内嵌在二进制中，按版本号顺序执行。

use bb8::Pool;
use bb8_postgres::PostgresConnectionManager;
use tokio_postgres::NoTls;
use tracing::{info, warn};

/// 迁移记录
struct Migration {
    version: i32,
    name: &'static str,
    sql: &'static str,
}

/// 所有迁移脚本列表
/// 按 version 升序排列，新增迁移只需在末尾追加。
fn all_migrations() -> Vec<Migration> {
    vec![
        Migration {
            version: 1,
            name: "init",
            sql: include_str!("schema/001_init.sql"),
        },
        Migration {
            version: 2,
            name: "users",
            sql: include_str!("schema/002_users.sql"),
        },
        Migration {
            version: 3,
            name: "rbac",
            sql: include_str!("schema/003_rbac.sql"),
        },
        Migration {
            version: 4,
            name: "data_model",
            sql: include_str!("schema/004_data_model.sql"),
        },
    ]
}

/// 执行数据库迁移
pub async fn run_migrations(
    pool: &Pool<PostgresConnectionManager<NoTls>>,
    database_url: &str,
) -> anyhow::Result<()> {
    // 确保数据库存在
    ensure_database_exists(database_url).await?;

    // 确保迁移记录表存在
    ensure_migrations_table(pool).await?;

    // 获取已执行的迁移
    let executed = get_executed_migrations(pool).await?;

    // 按顺序执行未执行的迁移
    let migrations = all_migrations();
    let mut applied = 0;

    for m in migrations {
        if executed.contains(&m.version) {
            continue;
        }

        info!("执行迁移 [{:03}] {}", m.version, m.name);

        let mut conn = pool.get().await?;
        let tx = conn.transaction().await?;

        match tx.batch_execute(m.sql).await {
            Ok(_) => {
                // 记录迁移
                tx.execute(
                    "INSERT INTO sys_migrations (version, name, applied_at) VALUES ($1, $2, NOW())",
                    &[&m.version, &m.name],
                )
                .await?;

                tx.commit().await?;
                info!("迁移 [{:03}] {} 完成", m.version, m.name);
                applied += 1;
            }
            Err(e) => {
                let _ = tx.rollback().await;
                // 尽可能打印详细的 PG 错误信息（列名/约束/具体 SQL 错误），
                // tokio_postgres::Error 的 Display 默认只给 "db error"，
                // 必须访问 .as_db_error() 才能拿到真实原因。
                let detail = if let Some(db_err) = e.as_db_error() {
                    format!(
                        "{} ({}: {})",
                        db_err.message(),
                        db_err.code().code(),
                        db_err.detail().unwrap_or("无详情")
                    )
                } else {
                    e.to_string()
                };
                warn!("迁移 [{:03}] {} 失败: {}", m.version, m.name, detail);
                return Err(anyhow::anyhow!(
                    "迁移失败 [{}] {}: {}",
                    m.version,
                    m.name,
                    detail
                ));
            }
        }
    }

    if applied == 0 {
        info!("数据库已是最新，无需迁移");
    } else {
        info!("共执行了 {} 个迁移", applied);
    }

    Ok(())
}

/// 确保数据库存在
async fn ensure_database_exists(database_url: &str) -> anyhow::Result<()> {
    let db_name = extract_db_name(database_url);
    let base_url = extract_base_url(database_url);

    // 先连接到 postgres 数据库检查目标数据库是否存在
    let pg_url = format!("{}/postgres", base_url);

    match tokio_postgres::connect(&pg_url, NoTls).await {
        Ok((client, connection)) => {
            // 后台运行连接任务
            tokio::spawn(async move {
                if let Err(e) = connection.await {
                    eprintln!("connection error: {}", e);
                }
            });

            let result = client
                .query_one("SELECT 1 FROM pg_database WHERE datname = $1", &[&db_name])
                .await;

            if result.is_err() {
                info!("数据库 {} 不存在，正在创建...", db_name);
                // CREATE DATABASE 不能在事务中执行
                let create_sql = format!("CREATE DATABASE {} ENCODING 'UTF8'", db_name);
                client.batch_execute(&create_sql).await?;
                info!("数据库 {} 创建成功", db_name);
            }

            Ok(())
        }
        Err(e) => {
            warn!("无法连接到 postgres 数据库检查是否存在: {}", e);
            info!("将直接连接目标数据库，假设其已存在");
            Ok(())
        }
    }
}

/// 确保迁移记录表存在
async fn ensure_migrations_table(
    pool: &Pool<PostgresConnectionManager<NoTls>>,
) -> anyhow::Result<()> {
    let conn = pool.get().await?;
    conn.batch_execute(
        r#"
        CREATE TABLE IF NOT EXISTS sys_migrations (
            version     INTEGER PRIMARY KEY,
            name        VARCHAR(100) NOT NULL,
            applied_at  TIMESTAMPTZ NOT NULL DEFAULT NOW()
        )
        "#,
    )
    .await?;

    Ok(())
}

/// 获取已执行的迁移版本列表
async fn get_executed_migrations(
    pool: &Pool<PostgresConnectionManager<NoTls>>,
) -> anyhow::Result<Vec<i32>> {
    let conn = pool.get().await?;
    let rows = conn
        .query(
            "SELECT version FROM sys_migrations ORDER BY version ASC",
            &[],
        )
        .await?;

    Ok(rows.iter().map(|r| r.get::<_, i32>("version")).collect())
}

/// 从数据库 URL 提取数据库名
fn extract_db_name(url: &str) -> String {
    url.rsplit('/')
        .next()
        .unwrap_or("webcraft")
        .split('?')
        .next()
        .unwrap_or("webcraft")
        .to_string()
}

/// 从数据库 URL 提取基础地址（去掉数据库名）
fn extract_base_url(url: &str) -> String {
    if let Some(pos) = url.rfind('/') {
        url[..pos].to_string()
    } else {
        url.to_string()
    }
}
