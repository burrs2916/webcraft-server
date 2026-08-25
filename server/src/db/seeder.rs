//! 系统初始化与种子数据
//!
//! 系统首次启动时，自动创建必要的初始数据：
//! - 默认权限
//! - 默认角色（超级管理员、管理员、普通用户）
//! - 默认超级管理员账号

use tracing::{info, warn};

use crate::db::DbPool;
use crate::repositories::permission_repo::PermissionRepository;
use crate::repositories::role_repo::RoleRepository;
use crate::repositories::user_repo::UserRepository;

/// 系统初始化器
pub struct SystemSeeder;

impl SystemSeeder {
    /// 运行所有种子数据
    pub async fn seed(pool: &DbPool) -> anyhow::Result<()> {
        info!("开始初始化系统种子数据...");

        Self::seed_permissions(pool).await?;
        Self::seed_roles(pool).await?;
        Self::seed_role_permissions(pool).await?;
        Self::seed_admin_user(pool).await?;

        info!("系统种子数据初始化完成");
        Ok(())
    }

    /// 初始化默认权限
    async fn seed_permissions(pool: &DbPool) -> anyhow::Result<()> {
        let permissions = [
            // 用户管理
            ("user:list", "用户列表", "api", None, 1),
            ("user:create", "创建用户", "api", None, 2),
            ("user:read", "查看用户", "api", None, 3),
            ("user:update", "更新用户", "api", None, 4),
            ("user:delete", "删除用户", "api", None, 5),
            // 角色管理
            ("role:list", "角色列表", "api", None, 10),
            ("role:create", "创建角色", "api", None, 11),
            ("role:read", "查看角色", "api", None, 12),
            ("role:update", "更新角色", "api", None, 13),
            ("role:delete", "删除角色", "api", None, 14),
            // 权限管理
            ("permission:list", "权限列表", "api", None, 20),
            ("permission:create", "创建权限", "api", None, 21),
            ("permission:update", "更新权限", "api", None, 22),
            ("permission:delete", "删除权限", "api", None, 23),
            // 数据模型管理
            ("data_model:list", "模型列表", "api", None, 30),
            ("data_model:create", "创建模型", "api", None, 31),
            ("data_model:read", "查看模型", "api", None, 32),
            ("data_model:update", "更新模型", "api", None, 33),
            ("data_model:delete", "删除模型", "api", None, 34),
            // 插件管理
            ("plugin:list", "插件列表", "api", None, 40),
            ("plugin:read", "查看插件", "api", None, 41),
            ("plugin:update", "配置插件", "api", None, 42),
            ("plugin:enable", "启用插件", "api", None, 43),
            ("plugin:disable", "禁用插件", "api", None, 44),
            // 系统管理
            ("system:config", "系统配置", "api", None, 50),
            ("system:audit", "审计日志", "api", None, 51),
        ];

        let mut count = 0;
        for (code, name, type_, parent_id, sort_order) in &permissions {
            match PermissionRepository::find_by_code(pool, code).await {
                Ok(Some(_)) => continue, // 已存在，跳过
                Ok(None) => {
                    match PermissionRepository::create(
                        pool,
                        name,
                        code,
                        None,
                        Some(type_),
                        *parent_id,
                        Some(*sort_order),
                    )
                    .await
                    {
                        Ok(_) => count += 1,
                        Err(e) => warn!("创建权限失败: {} - {}", code, e),
                    }
                }
                Err(e) => {
                    warn!("检查权限失败: {} - {}", code, e);
                }
            }
        }

        info!("权限初始化完成，新增 {} 个权限", count);
        Ok(())
    }

    /// 初始化默认角色
    async fn seed_roles(pool: &DbPool) -> anyhow::Result<()> {
        let roles = [
            ("super_admin", "超级管理员", "拥有系统所有权限", 1),
            ("admin", "管理员", "拥有大部分管理权限", 2),
            ("user", "普通用户", "基础业务操作权限", 3),
        ];

        let mut count = 0;
        for (code, name, description, sort_order) in &roles {
            match RoleRepository::find_by_code(pool, code).await {
                Ok(Some(_)) => continue,
                Ok(None) => {
                    match RoleRepository::create(
                        pool,
                        name,
                        code,
                        Some(description),
                        Some(*sort_order),
                    )
                    .await
                    {
                        Ok(_) => count += 1,
                        Err(e) => warn!("创建角色失败: {} - {}", code, e),
                    }
                }
                Err(e) => {
                    warn!("检查角色失败: {} - {}", code, e);
                }
            }
        }

        info!("角色初始化完成，新增 {} 个角色", count);
        Ok(())
    }

    /// 初始化角色-权限关联
    async fn seed_role_permissions(pool: &DbPool) -> anyhow::Result<()> {
        // 超级管理员拥有所有权限
        let super_admin_role = match RoleRepository::find_by_code(pool, "super_admin").await? {
            Some(r) => r,
            None => {
                warn!("超级管理员角色不存在，跳过权限分配");
                return Ok(());
            }
        };

        let all_permissions = PermissionRepository::list_all(pool).await?;
        let perm_ids: Vec<uuid::Uuid> = all_permissions.iter().map(|p| p.id).collect();

        if !perm_ids.is_empty() {
            match PermissionRepository::assign_permissions_to_role(
                pool,
                super_admin_role.id,
                &perm_ids,
            )
            .await
            {
                Ok(_) => {
                    info!("超级管理员角色已分配 {} 个权限", perm_ids.len());
                }
                Err(e) => {
                    warn!("分配超级管理员权限失败: {}", e);
                }
            }
        }

        Ok(())
    }

    /// 初始化默认超级管理员账号
    async fn seed_admin_user(pool: &DbPool) -> anyhow::Result<()> {
        let admin_username = "admin";

        // 检查是否已存在
        match UserRepository::find_by_username(pool, admin_username).await {
            Ok(Some(_)) => {
                info!("默认管理员账号已存在，跳过创建");
                return Ok(());
            }
            Ok(None) => {}
            Err(e) => {
                warn!("检查管理员账号失败: {}", e);
                return Ok(());
            }
        }

        // 创建管理员账号
        let user = match UserRepository::create(
            pool,
            admin_username,
            "admin123", // 默认密码，生产环境请修改
            Some("admin@example.com"),
            Some("系统管理员"),
        )
        .await
        {
            Ok(u) => u,
            Err(e) => {
                warn!("创建管理员账号失败: {}", e);
                return Ok(());
            }
        };

        // 分配超级管理员角色
        if let Ok(Some(role)) = RoleRepository::find_by_code(pool, "super_admin").await {
            match RoleRepository::assign_roles_to_user(pool, user.id, &[role.id]).await {
                Ok(_) => {
                    info!("管理员账号已分配超级管理员角色");
                }
                Err(e) => {
                    warn!("分配管理员角色失败: {}", e);
                }
            }
        }

        info!("默认管理员账号创建成功: admin / admin123");
        info!("⚠️  请尽快修改默认密码！");
        Ok(())
    }
}
