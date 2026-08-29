//! 路由加载器
//!
//! 从数据库加载路由配置，构建 axum Router。

use axum::middleware::from_fn_with_state;
use axum::Router;
use tracing::{error, info, warn};

use crate::handlers::{self, audit_log, auth, data_model, file_upload, plugin, rbac, static_file};
use crate::middleware::auth::auth_middleware;
use crate::middleware::permission::permission_middleware;
use crate::state::AppState;

use super::RouteConfig;

/// 路由加载器
pub struct RouteLoader;

impl RouteLoader {
    /// 从数据库加载路由并构建 Router
    ///
    /// 返回 Router<AppState>，表示需要 AppState 才能工作。
    /// 调用方需要最后调用 `.with_state(state)` 来提供状态。
    ///
    /// 重要：整个构建过程被 panic 安全地包裹，即使部分路由注册失败，
    /// 也会返回一个最小可用的 Router（至少包含健康检查端点）。
    pub async fn build_router(state: &AppState) -> Router<AppState> {
        // 从一个需要 AppState 的空 Router 开始
        let mut router = Router::<AppState>::new();

        // 第一步：注册健康检查（最重要，确保服务即使部分失败也能通过健康检查）
        router = router.route("/healthz", axum::routing::get(handlers::health::check));
        info!("已注册健康检查路由: GET /healthz");

        // 第二步：注册内置认证路由（不需要认证）
        match Self::safe_register("认证路由", || {
            Self::register_auth_routes(router.clone())
        }) {
            Ok(r) => {
                router = r;
                info!("内置认证路由注册成功");
            }
            Err(e) => {
                error!("内置认证路由注册失败，已跳过: {}", e);
            }
        }

        // 第三步：注册需要认证的路由组
        let state_clone = state.clone();
        match Self::safe_register("认证路由组", || {
            Self::register_protected_routes(router.clone(), &state_clone)
        }) {
            Ok(r) => {
                router = r;
                info!("内置认证路由组注册成功");
            }
            Err(e) => {
                error!("内置认证路由组注册失败，已跳过: {}", e);
            }
        }

        // 第四步：注册需要权限的路由组（RBAC 管理）
        let state_clone2 = state.clone();
        match Self::safe_register("管理路由组", || {
            Self::register_admin_routes(router.clone(), &state_clone2)
        }) {
            Ok(r) => {
                router = r;
                info!("内置管理路由组注册成功");
            }
            Err(e) => {
                error!("内置管理路由组注册失败，已跳过: {}", e);
            }
        }

        // 第五步：从数据库加载动态路由并注册
        let routes = Self::load_from_db(state).await.unwrap_or_else(|e| {
            warn!("从数据库加载路由失败，使用默认路由: {}", e);
            vec![]
        });

        info!("加载了 {} 条动态路由配置", routes.len());

        // 按 sort_order 排序，数字越小优先级越高
        let mut sorted_routes = routes.clone();
        sorted_routes.sort_by_key(|r| r.sort_order);

        // 按 (method, path) 去重：排序后第一条（优先级最高）胜出，
        // 后续重复项直接跳过并告警，避免 axum 因重叠路由 panic。
        // 注意：static.serve 会额外注册通配路径（/*path），也需要去重
        let mut seen = std::collections::HashSet::new();
        for route in sorted_routes {
            if !route.enabled {
                continue;
            }

            let method_upper = route.method.to_uppercase();
            let key = (method_upper.clone(), route.path.clone());
            if !seen.insert(key.clone()) {
                warn!(
                    "  跳过重复路由: {} {}（已存在同名路由，保留 sort_order 更小的）",
                    route.method, route.path
                );
                continue;
            }

            // static.serve 会额外注册通配路径，提前检查是否冲突
            if route.handler == "static.serve" {
                let wildcard_path = if route.path == "/" {
                    "/*path".to_string()
                } else {
                    format!("{}/*path", route.path.trim_end_matches('/'))
                };
                let wildcard_key = ("GET".to_string(), wildcard_path.clone());
                if !seen.insert(wildcard_key) {
                    warn!(
                        "  跳过静态文件通配路径冲突: {} -> {}（通配路径 {} 已被其他路由占用）",
                        route.path, route.handler, wildcard_path
                    );
                    // 只注册根路径，跳过通配路径（用 catch_unwind 保护）
                    let path_clone = route.path.clone();
                    match Self::safe_register("静态文件根路径", || {
                        router
                            .clone()
                            .route(&path_clone, axum::routing::get(static_file::serve))
                    }) {
                        Ok(r) => {
                            router = r;
                            info!(
                                "  注册路由: GET {} -> {}（仅根路径，通配路径冲突已跳过）",
                                route.path, route.handler
                            );
                        }
                        Err(e) => {
                            error!(
                                "  注册静态文件根路径失败: {} -> {}，原因: {}",
                                route.path, route.handler, e
                            );
                            seen.remove(&key);
                        }
                    }
                    continue;
                }
            }

            // 用 catch_unwind 包裹路由注册，防止单条路由冲突导致整个服务崩溃
            let router_clone = router.clone();
            let route_path = route.path.clone();
            let route_handler = route.handler.clone();
            let route_method = method_upper.clone();
            let key_clone = key.clone();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                Self::register_route(router_clone, &route)
            }));
            match result {
                Ok(r) => {
                    router = r;
                    info!(
                        "  注册路由: {} {} -> {}",
                        route_method, route_path, route_handler
                    );
                }
                Err(payload) => {
                    let msg = payload
                        .downcast_ref::<String>()
                        .map(|s| s.as_str())
                        .or_else(|| payload.downcast_ref::<&str>().copied())
                        .unwrap_or("未知错误");
                    error!(
                        "  注册路由失败: {} {} -> {}，已跳过。原因: {}",
                        route_method, route_path, route_handler, msg
                    );
                    // 从 seen 里移除，避免影响后续
                    seen.remove(&key_clone);
                }
            }
        }

        info!(
            "路由构建完成，共注册 {} 条动态路由（内置路由已单独统计）",
            routes.len()
        );
        router
    }

    /// 安全地注册一组路由，捕获 panic 并返回错误信息
    fn safe_register<F>(name: &str, f: F) -> Result<Router<AppState>, String>
    where
        F: FnOnce() -> Router<AppState>,
    {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
            Ok(router) => Ok(router),
            Err(payload) => {
                let msg = payload
                    .downcast_ref::<String>()
                    .map(|s| s.as_str())
                    .or_else(|| payload.downcast_ref::<&str>().copied())
                    .unwrap_or("未知错误");
                Err(format!("[{}] {}", name, msg))
            }
        }
    }

    /// 注册认证相关路由（公开访问）
    fn register_auth_routes(router: Router<AppState>) -> Router<AppState> {
        router
            .route("/api/auth/register", axum::routing::post(auth::register))
            .route("/api/auth/login", axum::routing::post(auth::login))
            .route(
                "/api/auth/refresh",
                axum::routing::post(auth::refresh_token),
            )
    }

    /// 注册需要认证的路由组
    fn register_protected_routes(router: Router<AppState>, state: &AppState) -> Router<AppState> {
        let protected_routes = Router::new()
            .route("/api/auth/me", axum::routing::get(auth::me))
            .route("/api/auth/roles", axum::routing::get(rbac::my_roles))
            .route(
                "/api/auth/permissions",
                axum::routing::get(rbac::my_permissions),
            )
            // 动态数据 CRUD API（面向业务用户）
            .route(
                "/api/data/:model_code",
                axum::routing::get(data_model::data_list).post(data_model::data_create),
            )
            .route(
                "/api/data/:model_code/:id",
                axum::routing::get(data_model::data_get)
                    .put(data_model::data_update)
                    .delete(data_model::data_delete),
            )
            // 文件上传/下载
            .route(
                "/api/files/upload",
                axum::routing::post(file_upload::upload_file),
            )
            .route("/api/files/:id", axum::routing::get(file_upload::get_file))
            .route(
                "/api/files/:id/download",
                axum::routing::get(file_upload::download_file),
            )
            .route_layer(from_fn_with_state(state.clone(), auth_middleware))
            .route_layer(from_fn_with_state(state.clone(), permission_middleware));

        router.merge(protected_routes)
    }

    /// 注册管理员路由组（需要认证 + 权限中间件，超级管理员才能访问）
    fn register_admin_routes(router: Router<AppState>, state: &AppState) -> Router<AppState> {
        // 角色管理 + 数据模型管理
        let admin_routes = Router::new()
            // 角色 CRUD
            .route(
                "/api/admin/roles",
                axum::routing::get(rbac::list_roles).post(rbac::create_role),
            )
            .route(
                "/api/admin/roles/:id",
                axum::routing::get(rbac::get_role)
                    .put(rbac::update_role)
                    .delete(rbac::delete_role),
            )
            // 权限 CRUD
            .route(
                "/api/admin/permissions",
                axum::routing::get(rbac::list_permissions).post(rbac::create_permission),
            )
            .route(
                "/api/admin/permissions/:id",
                axum::routing::get(rbac::get_permission)
                    .put(rbac::update_permission)
                    .delete(rbac::delete_permission),
            )
            // 角色-权限关联
            .route(
                "/api/admin/roles/:role_id/permissions",
                axum::routing::get(rbac::get_role_permissions)
                    .post(rbac::assign_permissions_to_role),
            )
            // 用户-角色关联
            .route(
                "/api/admin/users/:user_id/roles",
                axum::routing::get(rbac::get_user_roles).post(rbac::assign_roles_to_user),
            )
            // 数据模型 CRUD
            .route(
                "/api/admin/data-models",
                axum::routing::get(data_model::list_models).post(data_model::create_model),
            )
            .route(
                "/api/admin/data-models/:id",
                axum::routing::get(data_model::get_model)
                    .put(data_model::update_model)
                    .delete(data_model::delete_model),
            )
            // 模型字段 CRUD
            .route(
                "/api/admin/data-models/:model_id/fields",
                axum::routing::get(data_model::list_fields).post(data_model::create_field),
            )
            .route(
                "/api/admin/data-models/:model_id/fields/:field_id",
                axum::routing::get(data_model::get_field)
                    .put(data_model::update_field)
                    .delete(data_model::delete_field),
            )
            // 插件管理
            .route(
                "/api/admin/plugins",
                axum::routing::get(plugin::list_plugins),
            )
            .route(
                "/api/admin/plugins/:code",
                axum::routing::get(plugin::get_plugin).put(plugin::update_plugin_config),
            )
            .route(
                "/api/admin/plugins/:code/enable",
                axum::routing::post(plugin::enable_plugin),
            )
            .route(
                "/api/admin/plugins/:code/disable",
                axum::routing::post(plugin::disable_plugin),
            )
            // 审计日志
            .route(
                "/api/admin/audit-logs",
                axum::routing::get(audit_log::list_audit_logs),
            )
            .route(
                "/api/admin/audit-logs/:id",
                axum::routing::get(audit_log::get_audit_log),
            )
            // 文件管理
            .route(
                "/api/admin/files",
                axum::routing::get(file_upload::list_files),
            )
            .route(
                "/api/admin/files/:id",
                axum::routing::delete(file_upload::delete_file),
            )
            .route_layer(from_fn_with_state(state.clone(), auth_middleware))
            .route_layer(from_fn_with_state(state.clone(), permission_middleware));

        router.merge(admin_routes)
    }

    /// 从数据库加载路由配置
    async fn load_from_db(state: &AppState) -> Result<Vec<RouteConfig>, anyhow::Error> {
        let conn = state
            .db
            .get()
            .get()
            .await
            .map_err(|e| anyhow::anyhow!("获取数据库连接失败: {}", e))?;

        let rows = conn
            .query(
                "SELECT id, path, method, handler, auth_required, permission_key, 
                        rate_limit, cache_ttl, enabled, sort_order, config_json
                 FROM sys_routes 
                 WHERE enabled = true 
                 ORDER BY sort_order ASC, id ASC",
                &[],
            )
            .await?;

        Ok(rows.iter().map(RouteConfig::from_row).collect())
    }

    /// 注册单条路由
    fn register_route(mut router: Router<AppState>, route: &RouteConfig) -> Router<AppState> {
        let method = route.method.to_uppercase();

        // 静态文件服务：特殊处理，用通配路径
        if route.handler == "static.serve" {
            // 处理根路径
            router = router.route(&route.path, axum::routing::get(static_file::serve));
            // 处理子路径通配（axum 0.7 用 /*path 语法）
            let wildcard_path = if route.path == "/" {
                "/*path".to_string()
            } else {
                format!("{}/*path", route.path.trim_end_matches('/'))
            };
            router = router.route(&wildcard_path, axum::routing::get(static_file::serve));
            return router;
        }

        // 普通 handler：查找 handler 注册表并注册
        let method_router = handlers::build_method_router(&route.handler, &method);

        if let Some(mr) = method_router {
            router = router.route(&route.path, mr);
            info!("  注册路由: {} {} -> {}", method, route.path, route.handler);
        } else {
            warn!(
                "  跳过未知 handler: {} {} -> {}",
                method, route.path, route.handler
            );
        }

        router
    }
}
