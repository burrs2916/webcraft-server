//! 钩子/事件系统
//!
//! 提供全局钩子注册和触发机制，插件可以通过钩子在关键节点注入自定义逻辑。
//!
//! # 内置钩子点
//! - `request:before` - 请求处理前
//! - `request:after` - 请求处理后
//! - `user:created` - 用户创建后
//! - `user:logged_in` - 用户登录后
//! - `data:created` - 数据创建后（动态数据模型）
//! - `data:updated` - 数据更新后（动态数据模型）
//! - `data:deleted` - 数据删除后（动态数据模型）

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use tokio::sync::RwLock;
use tracing::{debug, warn};

/// 钩子上下文
#[derive(Debug, Clone, Default)]
pub struct HookContext {
    /// 钩子名称
    pub hook_name: String,
    /// 事件数据（JSON 格式）
    pub data: serde_json::Value,
    /// 附加元数据
    pub metadata: HashMap<String, String>,
}

impl HookContext {
    pub fn new(hook_name: &str, data: serde_json::Value) -> Self {
        Self {
            hook_name: hook_name.to_string(),
            data,
            metadata: HashMap::new(),
        }
    }

    pub fn with_meta(mut self, key: &str, value: &str) -> Self {
        self.metadata.insert(key.to_string(), value.to_string());
        self
    }
}

/// 钩子执行结果
#[derive(Debug)]
pub enum HookResult {
    /// 继续执行下一个钩子
    Continue,
    /// 中止钩子链（携带错误信息）
    Abort(String),
}

/// 钩子 Handler Trait
#[async_trait]
pub trait HookHandler: Send + Sync {
    /// 钩子名称（用于标识）
    fn name(&self) -> &str;

    /// 处理钩子事件
    async fn handle(&self, ctx: &mut HookContext) -> HookResult;
}

/// 钩子管理器
pub struct HookManager {
    /// 已注册的钩子处理器（hook_name -> Vec<Handler>）
    handlers: RwLock<HashMap<String, Vec<Arc<dyn HookHandler>>>>,
}

impl HookManager {
    /// 创建钩子管理器
    pub fn new() -> Self {
        Self {
            handlers: RwLock::new(HashMap::new()),
        }
    }

    /// 注册钩子
    pub async fn register(&self, hook_name: &str, handler: Arc<dyn HookHandler>) {
        let mut handlers = self.handlers.write().await;
        handlers
            .entry(hook_name.to_string())
            .or_insert_with(Vec::new)
            .push(handler);
        debug!("注册钩子: {}", hook_name);
    }

    /// 触发钩子
    ///
    /// 按注册顺序依次执行所有钩子处理器。
    /// 如果某个处理器返回 Abort，则中止后续处理器。
    pub async fn trigger(&self, hook_name: &str, mut ctx: HookContext) -> HookResult {
        let handlers = self.handlers.read().await;

        if let Some(handler_list) = handlers.get(hook_name) {
            debug!("触发钩子: {} ({} 个处理器)", hook_name, handler_list.len());

            for handler in handler_list {
                match handler.handle(&mut ctx).await {
                    HookResult::Continue => continue,
                    HookResult::Abort(msg) => {
                        warn!("钩子链被中止: {} - {}: {}", hook_name, handler.name(), msg);
                        return HookResult::Abort(msg);
                    }
                }
            }
        }

        HookResult::Continue
    }

    /// 检查某个钩子是否有注册的处理器
    pub async fn has_handlers(&self, hook_name: &str) -> bool {
        let handlers = self.handlers.read().await;
        handlers
            .get(hook_name)
            .map(|h| !h.is_empty())
            .unwrap_or(false)
    }

    /// 获取所有已注册的钩子名称
    pub async fn list_hooks(&self) -> Vec<String> {
        let handlers = self.handlers.read().await;
        handlers.keys().cloned().collect()
    }

    /// 移除某个钩子的所有处理器
    pub async fn unregister_all(&self, hook_name: &str) {
        let mut handlers = self.handlers.write().await;
        handlers.remove(hook_name);
        debug!("移除钩子所有处理器: {}", hook_name);
    }
}

impl Default for HookManager {
    fn default() -> Self {
        Self::new()
    }
}

// ==================== 内置钩子常量 ====================

/// 请求处理前
pub const HOOK_REQUEST_BEFORE: &str = "request:before";
/// 请求处理后
pub const HOOK_REQUEST_AFTER: &str = "request:after";
/// 用户创建后
pub const HOOK_USER_CREATED: &str = "user:created";
/// 用户登录后
pub const HOOK_USER_LOGGED_IN: &str = "user:logged_in";
/// 数据创建后
pub const HOOK_DATA_CREATED: &str = "data:created";
/// 数据更新后
pub const HOOK_DATA_UPDATED: &str = "data:updated";
/// 数据删除后
pub const HOOK_DATA_DELETED: &str = "data:deleted";
