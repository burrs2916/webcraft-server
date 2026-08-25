//! 角色仓库
//!
//! 封装角色相关的数据库操作。

use uuid::Uuid;

use crate::db::DbPool;
use crate::models::role::{Role, RoleStatus};

/// 角色仓库
pub struct RoleRepository;

impl RoleRepository {
    /// 根据 ID 查找角色
    pub async fn find_by_id(
        pool: &DbPool,
        role_id: Uuid,
    ) -> anyhow::Result<Option<Role>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, code, description, sort_order, status,
                        created_at, updated_at, deleted_at
                 FROM sys_roles
                 WHERE id = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&role_id],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Role::from_row(&rows[0])))
        }
    }

    /// 根据编码查找角色
    pub async fn find_by_code(
        pool: &DbPool,
        code: &str,
    ) -> anyhow::Result<Option<Role>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, code, description, sort_order, status,
                        created_at, updated_at, deleted_at
                 FROM sys_roles
                 WHERE code = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&code],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Role::from_row(&rows[0])))
        }
    }

    /// 获取所有角色列表
    pub async fn list_all(
        pool: &DbPool,
    ) -> anyhow::Result<Vec<Role>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, code, description, sort_order, status,
                        created_at, updated_at, deleted_at
                 FROM sys_roles
                 WHERE deleted_at IS NULL
                 ORDER BY sort_order ASC, id ASC",
                &[],
            )
            .await?;

        Ok(rows.iter().map(Role::from_row).collect())
    }

    /// 创建角色
    pub async fn create(
        pool: &DbPool,
        name: &str,
        code: &str,
        description: Option<&str>,
        sort_order: Option<i32>,
    ) -> anyhow::Result<Role> {
        let status = RoleStatus::Active.as_str();
        let sort = sort_order.unwrap_or(0);

        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "INSERT INTO sys_roles (name, code, description, sort_order, status)
                 VALUES ($1, $2, $3, $4, $5)
                 RETURNING id, name, code, description, sort_order, status,
                           created_at, updated_at, deleted_at",
                &[&name, &code, &description, &sort, &status],
            )
            .await?;

        Ok(Role::from_row(&row))
    }

    /// 更新角色
    pub async fn update(
        pool: &DbPool,
        role_id: Uuid,
        name: Option<&str>,
        description: Option<&str>,
        sort_order: Option<i32>,
        status: Option<&str>,
    ) -> anyhow::Result<Option<Role>> {
        let conn = pool.get().get().await?;

        // 先获取当前角色
        let current = match Self::find_by_id(pool, role_id).await? {
            Some(r) => r,
            None => return Ok(None),
        };

        // 确定要更新的值
        let new_name = name.unwrap_or(&current.name);
        let new_desc = description.or(current.description.as_deref());
        let new_sort = sort_order.unwrap_or(current.sort_order);
        let new_status = status.unwrap_or(current.status.as_str());

        let row = conn
            .query_one(
                "UPDATE sys_roles 
                 SET name = $1, description = $2, sort_order = $3, status = $4, updated_at = NOW()
                 WHERE id = $5 AND deleted_at IS NULL
                 RETURNING id, name, code, description, sort_order, status,
                           created_at, updated_at, deleted_at",
                &[&new_name, &new_desc, &new_sort, &new_status, &role_id],
            )
            .await?;

        Ok(Some(Role::from_row(&row)))
    }

    /// 删除角色（软删除）
    pub async fn delete(
        pool: &DbPool,
        role_id: Uuid,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let result = conn
            .execute(
                "UPDATE sys_roles SET deleted_at = NOW(), updated_at = NOW()
                 WHERE id = $1 AND deleted_at IS NULL AND code != 'super_admin'",
                &[&role_id],
            )
            .await?;

        Ok(result > 0)
    }

    /// 检查角色编码是否已存在
    pub async fn code_exists(
        pool: &DbPool,
        code: &str,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "SELECT COUNT(*) FROM sys_roles WHERE code = $1 AND deleted_at IS NULL",
                &[&code],
            )
            .await?;
        let count: i64 = row.get(0);
        Ok(count > 0)
    }

    /// 获取用户的角色列表
    pub async fn get_user_roles(
        pool: &DbPool,
        user_id: Uuid,
    ) -> anyhow::Result<Vec<Role>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT r.id, r.name, r.code, r.description, r.sort_order, r.status,
                        r.created_at, r.updated_at, r.deleted_at
                 FROM sys_roles r
                 INNER JOIN sys_user_roles ur ON r.id = ur.role_id
                 WHERE ur.user_id = $1 AND r.deleted_at IS NULL
                 ORDER BY r.sort_order ASC, r.id ASC",
                &[&user_id],
            )
            .await?;

        Ok(rows.iter().map(Role::from_row).collect())
    }

    /// 分配角色给用户
    pub async fn assign_roles_to_user(
        pool: &DbPool,
        user_id: Uuid,
        role_ids: &[Uuid],
    ) -> anyhow::Result<()> {
        let mut conn = pool.get().get().await?;

        // 开启事务
        let tx = conn.transaction().await?;

        // 先删除原有角色
        tx.execute(
            "DELETE FROM sys_user_roles WHERE user_id = $1",
            &[&user_id],
        )
        .await?;

        // 批量插入新角色
        for role_id in role_ids {
            tx.execute(
                "INSERT INTO sys_user_roles (user_id, role_id) VALUES ($1, $2)
                 ON CONFLICT (user_id, role_id) DO NOTHING",
                &[&user_id, role_id],
            )
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    /// 检查用户是否拥有指定角色
    pub async fn user_has_role(
        pool: &DbPool,
        user_id: Uuid,
        role_code: &str,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "SELECT COUNT(*)
                 FROM sys_user_roles ur
                 INNER JOIN sys_roles r ON ur.role_id = r.id
                 WHERE ur.user_id = $1 AND r.code = $2 AND r.deleted_at IS NULL",
                &[&user_id, &role_code],
            )
            .await?;
        let count: i64 = row.get(0);
        Ok(count > 0)
    }
}
