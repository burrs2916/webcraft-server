//! 插件仓库
//!
//! 封装插件相关的数据库操作。

use uuid::Uuid;

use crate::db::DbPool;
use crate::models::plugin::PluginEntity;

/// 插件仓库
pub struct PluginRepository;

impl PluginRepository {
    /// 根据 ID 查找插件
    pub async fn find_by_id(
        pool: &DbPool,
        plugin_id: Uuid,
    ) -> anyhow::Result<Option<PluginEntity>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, code, name, version, description, author, icon,
                        enabled, settings, sort_order, status, installed_at,
                        created_at, updated_at, deleted_at
                 FROM sys_plugins
                 WHERE id = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&plugin_id],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PluginEntity::from_row(&rows[0])))
        }
    }

    /// 根据编码查找插件
    pub async fn find_by_code(
        pool: &DbPool,
        code: &str,
    ) -> anyhow::Result<Option<PluginEntity>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, code, name, version, description, author, icon,
                        enabled, settings, sort_order, status, installed_at,
                        created_at, updated_at, deleted_at
                 FROM sys_plugins
                 WHERE code = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&code],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(PluginEntity::from_row(&rows[0])))
        }
    }

    /// 获取所有插件列表
    pub async fn list_all(
        pool: &DbPool,
    ) -> anyhow::Result<Vec<PluginEntity>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, code, name, version, description, author, icon,
                        enabled, settings, sort_order, status, installed_at,
                        created_at, updated_at, deleted_at
                 FROM sys_plugins
                 WHERE deleted_at IS NULL
                 ORDER BY sort_order ASC, id ASC",
                &[],
            )
            .await?;

        Ok(rows.iter().map(PluginEntity::from_row).collect())
    }

    /// 获取已启用的插件列表
    pub async fn list_enabled(
        pool: &DbPool,
    ) -> anyhow::Result<Vec<PluginEntity>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, code, name, version, description, author, icon,
                        enabled, settings, sort_order, status, installed_at,
                        created_at, updated_at, deleted_at
                 FROM sys_plugins
                 WHERE deleted_at IS NULL AND enabled = true AND status = 'active'
                 ORDER BY sort_order ASC, id ASC",
                &[],
            )
            .await?;

        Ok(rows.iter().map(PluginEntity::from_row).collect())
    }

    /// 创建插件记录
    pub async fn create(
        pool: &DbPool,
        code: &str,
        name: &str,
        version: &str,
        description: Option<&str>,
        author: Option<&str>,
        icon: Option<&str>,
    ) -> anyhow::Result<PluginEntity> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "INSERT INTO sys_plugins (code, name, version, description, author, icon, installed_at)
                 VALUES ($1, $2, $3, $4, $5, $6, NOW())
                 RETURNING id, code, name, version, description, author, icon,
                           enabled, settings, sort_order, status, installed_at,
                           created_at, updated_at, deleted_at",
                &[&code, &name, &version, &description, &author, &icon],
            )
            .await?;

        Ok(PluginEntity::from_row(&row))
    }

    /// 更新插件配置
    pub async fn update_config(
        pool: &DbPool,
        code: &str,
        enabled: Option<bool>,
        settings: Option<&serde_json::Value>,
    ) -> anyhow::Result<Option<PluginEntity>> {
        // 先获取当前配置
        let current = match Self::find_by_code(pool, code).await? {
            Some(p) => p,
            None => return Ok(None),
        };

        let new_enabled = enabled.unwrap_or(current.enabled);
        let new_settings = settings.cloned().unwrap_or(current.settings);

        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "UPDATE sys_plugins 
                 SET enabled = $1, settings = $2, updated_at = NOW()
                 WHERE code = $3 AND deleted_at IS NULL
                 RETURNING id, code, name, version, description, author, icon,
                           enabled, settings, sort_order, status, installed_at,
                           created_at, updated_at, deleted_at",
                &[&new_enabled, &new_settings, &code],
            )
            .await?;

        Ok(Some(PluginEntity::from_row(&row)))
    }

    /// 启用/禁用插件
    pub async fn set_enabled(
        pool: &DbPool,
        code: &str,
        enabled: bool,
    ) -> anyhow::Result<Option<PluginEntity>> {
        let conn = pool.get().get().await?;
        let result = conn
            .query_opt(
                "UPDATE sys_plugins 
                 SET enabled = $1, updated_at = NOW()
                 WHERE code = $2 AND deleted_at IS NULL
                 RETURNING id, code, name, version, description, author, icon,
                           enabled, settings, sort_order, status, installed_at,
                           created_at, updated_at, deleted_at",
                &[&enabled, &code],
            )
            .await?;

        Ok(result.map(|row| PluginEntity::from_row(&row)))
    }

    /// 删除插件（软删除）
    pub async fn delete(
        pool: &DbPool,
        code: &str,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let result = conn
            .execute(
                "UPDATE sys_plugins SET deleted_at = NOW(), updated_at = NOW()
                 WHERE code = $1 AND deleted_at IS NULL",
                &[&code],
            )
            .await?;

        Ok(result > 0)
    }

    /// 检查插件编码是否已存在
    pub async fn code_exists(
        pool: &DbPool,
        code: &str,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "SELECT COUNT(*) FROM sys_plugins WHERE code = $1 AND deleted_at IS NULL",
                &[&code],
            )
            .await?;
        let count: i64 = row.get(0);
        Ok(count > 0)
    }
}
