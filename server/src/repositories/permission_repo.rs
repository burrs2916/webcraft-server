//! 权限仓库
//!
//! 封装权限相关的数据库操作。

use uuid::Uuid;

use crate::db::DbPool;
use crate::models::permission::{Permission, PermissionStatus};

/// 权限仓库
pub struct PermissionRepository;

impl PermissionRepository {
    /// 根据 ID 查找权限
    pub async fn find_by_id(
        pool: &DbPool,
        perm_id: Uuid,
    ) -> anyhow::Result<Option<Permission>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, code, description, type, parent_id, sort_order, status,
                        created_at, updated_at, deleted_at
                 FROM sys_permissions
                 WHERE id = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&perm_id],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Permission::from_row(&rows[0])))
        }
    }

    /// 根据编码查找权限
    pub async fn find_by_code(
        pool: &DbPool,
        code: &str,
    ) -> anyhow::Result<Option<Permission>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, code, description, type, parent_id, sort_order, status,
                        created_at, updated_at, deleted_at
                 FROM sys_permissions
                 WHERE code = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&code],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(Permission::from_row(&rows[0])))
        }
    }

    /// 获取所有权限列表
    pub async fn list_all(
        pool: &DbPool,
    ) -> anyhow::Result<Vec<Permission>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, code, description, type, parent_id, sort_order, status,
                        created_at, updated_at, deleted_at
                 FROM sys_permissions
                 WHERE deleted_at IS NULL
                 ORDER BY sort_order ASC, id ASC",
                &[],
            )
            .await?;

        Ok(rows.iter().map(Permission::from_row).collect())
    }

    /// 创建权限
    pub async fn create(
        pool: &DbPool,
        name: &str,
        code: &str,
        description: Option<&str>,
        type_: Option<&str>,
        parent_id: Option<Uuid>,
        sort_order: Option<i32>,
    ) -> anyhow::Result<Permission> {
        let status = PermissionStatus::Active.as_str();
        let type_str = type_.unwrap_or("api");
        let sort = sort_order.unwrap_or(0);

        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "INSERT INTO sys_permissions (name, code, description, type, parent_id, sort_order, status)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 RETURNING id, name, code, description, type, parent_id, sort_order, status,
                           created_at, updated_at, deleted_at",
                &[&name, &code, &description, &type_str, &parent_id, &sort, &status],
            )
            .await?;

        Ok(Permission::from_row(&row))
    }

    /// 更新权限
    pub async fn update(
        pool: &DbPool,
        perm_id: Uuid,
        name: Option<&str>,
        description: Option<&str>,
        parent_id: Option<Uuid>,
        sort_order: Option<i32>,
        status: Option<&str>,
    ) -> anyhow::Result<Option<Permission>> {
        // 先获取当前权限
        let current = match Self::find_by_id(pool, perm_id).await? {
            Some(p) => p,
            None => return Ok(None),
        };

        // 确定要更新的值
        let new_name = name.unwrap_or(&current.name);
        let new_desc = description.or(current.description.as_deref());
        let new_parent = if parent_id.is_some() {
            parent_id
        } else {
            current.parent_id
        };
        let new_sort = sort_order.unwrap_or(current.sort_order);
        let new_status = status.unwrap_or(current.status.as_str());

        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "UPDATE sys_permissions 
                 SET name = $1, description = $2, parent_id = $3, sort_order = $4, status = $5, updated_at = NOW()
                 WHERE id = $6 AND deleted_at IS NULL
                 RETURNING id, name, code, description, type, parent_id, sort_order, status,
                           created_at, updated_at, deleted_at",
                &[&new_name, &new_desc, &new_parent, &new_sort, &new_status, &perm_id],
            )
            .await?;

        Ok(Some(Permission::from_row(&row)))
    }

    /// 删除权限（软删除）
    pub async fn delete(
        pool: &DbPool,
        perm_id: Uuid,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let result = conn
            .execute(
                "UPDATE sys_permissions SET deleted_at = NOW(), updated_at = NOW()
                 WHERE id = $1 AND deleted_at IS NULL",
                &[&perm_id],
            )
            .await?;

        Ok(result > 0)
    }

    /// 检查权限编码是否已存在
    pub async fn code_exists(
        pool: &DbPool,
        code: &str,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "SELECT COUNT(*) FROM sys_permissions WHERE code = $1 AND deleted_at IS NULL",
                &[&code],
            )
            .await?;
        let count: i64 = row.get(0);
        Ok(count > 0)
    }

    /// 获取角色的权限列表
    pub async fn get_role_permissions(
        pool: &DbPool,
        role_id: Uuid,
    ) -> anyhow::Result<Vec<Permission>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT p.id, p.name, p.code, p.description, p.type, p.parent_id, p.sort_order, p.status,
                        p.created_at, p.updated_at, p.deleted_at
                 FROM sys_permissions p
                 INNER JOIN sys_role_permissions rp ON p.id = rp.permission_id
                 WHERE rp.role_id = $1 AND p.deleted_at IS NULL
                 ORDER BY p.sort_order ASC, p.id ASC",
                &[&role_id],
            )
            .await?;

        Ok(rows.iter().map(Permission::from_row).collect())
    }

    /// 获取用户的所有权限（通过角色关联）
    pub async fn get_user_permissions(
        pool: &DbPool,
        user_id: Uuid,
    ) -> anyhow::Result<Vec<Permission>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT DISTINCT p.id, p.name, p.code, p.description, p.type, p.parent_id, p.sort_order, p.status,
                        p.created_at, p.updated_at, p.deleted_at
                 FROM sys_permissions p
                 INNER JOIN sys_role_permissions rp ON p.id = rp.permission_id
                 INNER JOIN sys_user_roles ur ON rp.role_id = ur.role_id
                 INNER JOIN sys_roles r ON ur.role_id = r.id
                 WHERE ur.user_id = $1 
                   AND p.deleted_at IS NULL 
                   AND r.deleted_at IS NULL
                   AND r.status = 'active'
                 ORDER BY p.sort_order ASC, p.id ASC",
                &[&user_id],
            )
            .await?;

        Ok(rows.iter().map(Permission::from_row).collect())
    }

    /// 获取用户的权限编码列表（用于快速权限检查）
    pub async fn get_user_permission_codes(
        pool: &DbPool,
        user_id: Uuid,
    ) -> anyhow::Result<Vec<String>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT DISTINCT p.code
                 FROM sys_permissions p
                 INNER JOIN sys_role_permissions rp ON p.id = rp.permission_id
                 INNER JOIN sys_user_roles ur ON rp.role_id = ur.role_id
                 INNER JOIN sys_roles r ON ur.role_id = r.id
                 WHERE ur.user_id = $1 
                   AND p.deleted_at IS NULL 
                   AND r.deleted_at IS NULL
                   AND r.status = 'active'
                   AND p.status = 'active'",
                &[&user_id],
            )
            .await?;

        Ok(rows.iter().map(|r| r.get::<_, String>("code")).collect())
    }

    /// 分配权限给角色
    pub async fn assign_permissions_to_role(
        pool: &DbPool,
        role_id: Uuid,
        permission_ids: &[Uuid],
    ) -> anyhow::Result<()> {
        let mut conn = pool.get().get().await?;

        // 开启事务
        let tx = conn.transaction().await?;

        // 先删除原有权限
        tx.execute(
            "DELETE FROM sys_role_permissions WHERE role_id = $1",
            &[&role_id],
        )
        .await?;

        // 批量插入新权限
        for perm_id in permission_ids {
            tx.execute(
                "INSERT INTO sys_role_permissions (role_id, permission_id) VALUES ($1, $2)
                 ON CONFLICT (role_id, permission_id) DO NOTHING",
                &[&role_id, perm_id],
            )
            .await?;
        }

        tx.commit().await?;
        Ok(())
    }

    /// 检查用户是否拥有指定权限
    pub async fn user_has_permission(
        pool: &DbPool,
        user_id: Uuid,
        permission_code: &str,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "SELECT COUNT(*)
                 FROM sys_permissions p
                 INNER JOIN sys_role_permissions rp ON p.id = rp.permission_id
                 INNER JOIN sys_user_roles ur ON rp.role_id = ur.role_id
                 INNER JOIN sys_roles r ON ur.role_id = r.id
                 WHERE ur.user_id = $1 
                   AND p.code = $2 
                   AND p.deleted_at IS NULL 
                   AND r.deleted_at IS NULL
                   AND p.status = 'active'
                   AND r.status = 'active'",
                &[&user_id, &permission_code],
            )
            .await?;
        let count: i64 = row.get(0);
        Ok(count > 0)
    }

    /// 检查用户是否是超级管理员
    pub async fn is_super_admin(
        pool: &DbPool,
        user_id: Uuid,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "SELECT COUNT(*)
                 FROM sys_user_roles ur
                 INNER JOIN sys_roles r ON ur.role_id = r.id
                 WHERE ur.user_id = $1 AND r.code = 'super_admin' AND r.deleted_at IS NULL",
                &[&user_id],
            )
            .await?;
        let count: i64 = row.get(0);
        Ok(count > 0)
    }
}
