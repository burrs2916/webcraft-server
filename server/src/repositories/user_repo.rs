//! 用户仓库
//!
//! 封装用户相关的数据库操作。

use uuid::Uuid;

use crate::db::DbPool;
use crate::models::user::{User, UserStatus};
use crate::utils::hash;

/// 用户仓库
pub struct UserRepository;

impl UserRepository {
    /// 根据用户名查找用户
    pub async fn find_by_username(
        pool: &DbPool,
        username: &str,
    ) -> anyhow::Result<Option<User>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, username, email, password_hash, nickname, avatar, status,
                        last_login_at, last_login_ip, created_at, updated_at, deleted_at
                 FROM sys_users
                 WHERE username = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&username],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(User::from_row(&rows[0])))
        }
    }

    /// 根据邮箱查找用户
    pub async fn find_by_email(
        pool: &DbPool,
        email: &str,
    ) -> anyhow::Result<Option<User>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, username, email, password_hash, nickname, avatar, status,
                        last_login_at, last_login_ip, created_at, updated_at, deleted_at
                 FROM sys_users
                 WHERE email = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&email],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(User::from_row(&rows[0])))
        }
    }

    /// 根据 ID 查找用户
    pub async fn find_by_id(
        pool: &DbPool,
        user_id: Uuid,
    ) -> anyhow::Result<Option<User>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, username, email, password_hash, nickname, avatar, status,
                        last_login_at, last_login_ip, created_at, updated_at, deleted_at
                 FROM sys_users
                 WHERE id = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&user_id],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(User::from_row(&rows[0])))
        }
    }

    /// 创建新用户
    pub async fn create(
        pool: &DbPool,
        username: &str,
        password: &str,
        email: Option<&str>,
        nickname: Option<&str>,
    ) -> anyhow::Result<User> {
        let password_hash = hash::hash_password(password)?;
        let status = UserStatus::Active.as_str();

        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "INSERT INTO sys_users (username, email, password_hash, nickname, status)
                 VALUES ($1, $2, $3, $4, $5)
                 RETURNING id, username, email, password_hash, nickname, avatar, status,
                           last_login_at, last_login_ip, created_at, updated_at, deleted_at",
                &[&username, &email, &password_hash, &nickname, &status],
            )
            .await?;

        Ok(User::from_row(&row))
    }

    /// 更新最后登录信息
    pub async fn update_last_login(
        pool: &DbPool,
        user_id: Uuid,
        ip: Option<&str>,
    ) -> anyhow::Result<()> {
        let conn = pool.get().get().await?;
        conn.execute(
            "UPDATE sys_users SET last_login_at = NOW(), last_login_ip = $2, updated_at = NOW()
             WHERE id = $1",
            &[&user_id, &ip],
        )
        .await?;
        Ok(())
    }

    /// 检查用户名是否已存在
    pub async fn username_exists(
        pool: &DbPool,
        username: &str,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "SELECT COUNT(*) FROM sys_users WHERE username = $1 AND deleted_at IS NULL",
                &[&username],
            )
            .await?;
        let count: i64 = row.get(0);
        Ok(count > 0)
    }

    /// 检查邮箱是否已存在
    pub async fn email_exists(
        pool: &DbPool,
        email: &str,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "SELECT COUNT(*) FROM sys_users WHERE email = $1 AND deleted_at IS NULL",
                &[&email],
            )
            .await?;
        let count: i64 = row.get(0);
        Ok(count > 0)
    }
}
