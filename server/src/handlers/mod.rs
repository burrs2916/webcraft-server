//! 内置 Handler 集合
//!
//! Handler 是路由的实际执行者。每个 handler 有一个唯一标识（如 "health.check"），
//! 路由配置通过 handler 字段绑定到对应的处理函数。

use axum::routing::MethodRouter;

use crate::state::AppState;

pub mod audit_log;
pub mod auth;
pub mod data_model;
pub mod file_upload;
pub mod health;
pub mod plugin;
pub mod rbac;
pub mod static_file;

/// Handler 工厂
///
/// 封装不同方法的 MethodRouter，用于动态路由注册。
#[derive(Clone)]
pub struct HandlerFactory {
    pub get: Option<MethodRouter<AppState>>,
    pub post: Option<MethodRouter<AppState>>,
    pub put: Option<MethodRouter<AppState>>,
    pub delete: Option<MethodRouter<AppState>>,
    pub patch: Option<MethodRouter<AppState>>,
}

impl HandlerFactory {
    /// 创建只有 GET 方法的 handler
    pub fn get<H, T>(handler: H) -> Self
    where
        H: axum::handler::Handler<T, AppState> + Clone + Send + 'static,
        T: 'static,
    {
        Self {
            get: Some(axum::routing::get(handler)),
            post: None,
            put: None,
            delete: None,
            patch: None,
        }
    }

    /// 根据方法名获取对应的 MethodRouter
    pub fn method_router(&self, method: &str) -> Option<MethodRouter<AppState>> {
        match method.to_uppercase().as_str() {
            "GET" => self.get.clone(),
            "POST" => self.post.clone(),
            "PUT" => self.put.clone(),
            "DELETE" => self.delete.clone(),
            "PATCH" => self.patch.clone(),
            _ => None,
        }
    }
}

/// 获取所有内置 handler 的注册表
///
/// 返回 (handler_name, HandlerFactory) 列表，路由引擎根据这个表
/// 将数据库中的路由配置映射到实际的 handler 函数。
pub fn all_handlers() -> Vec<(&'static str, HandlerFactory)> {
    vec![
        // health
        ("health.check", HandlerFactory::get(health::check)),
        // static
        ("static.serve", HandlerFactory::get(static_file::serve)),
    ]
}

/// 根据 handler 名称和 HTTP 方法，获取 MethodRouter
///
/// M1 简化实现：直接用 axum 的 Router，handler 名称对应处理函数。
/// 后续可以优化为更灵活的动态分发。
pub fn build_method_router(handler_name: &str, method: &str) -> Option<MethodRouter<AppState>> {
    match (handler_name, method.to_uppercase().as_str()) {
        ("health.check", "GET") => {
            Some(axum::routing::get(health::check))
        }
        ("static.serve", "GET") => {
            // 静态文件服务需要匹配路径通配符，由路由引擎特殊处理
            None
        }
        _ => None,
    }
}
