//! 插件 Trait 定义
//!
//! 所有插件必须实现 `Plugin` trait，插件管理器通过该 trait 管理插件生命周期。

use async_trait::async_trait;

use crate::state::AppState;

/// 插件信息
#[derive(Debug, Clone)]
pub struct PluginInfo {
    /// 插件唯一标识（如 "example-plugin"）
    pub code: String,
    /// 插件名称
    pub name: String,
    /// 插件版本
    pub version: String,
    /// 插件描述
    pub description: String,
    /// 作者
    pub author: String,
    /// 插件图标
    pub icon: Option<String>,
}

/// 插件配置
#[derive(Debug, Clone, Default)]
pub struct PluginConfig {
    /// 是否启用
    pub enabled: bool,
    /// 配置项（JSON 格式）
    pub settings: serde_json::Value,
}

/// 插件 Trait
///
/// 所有插件必须实现此 trait。插件的生命周期：
/// 1. `new()` - 创建插件实例
/// 2. `on_load()` - 插件被加载时调用（系统启动时）
/// 3. `on_enable()` - 插件被启用时调用
/// 4. `on_disable()` - 插件被禁用时调用
/// 5. `on_unload()` - 插件被卸载时调用（系统关闭时）
#[async_trait]
pub trait Plugin: Send + Sync {
    /// 获取插件信息
    fn info(&self) -> &PluginInfo;

    /// 插件加载时调用（系统启动阶段）
    ///
    /// 在此阶段可以注册路由、钩子、数据模型等。
    async fn on_load(&self, ctx: &PluginContext) -> anyhow::Result<()> {
        let _ = ctx;
        Ok(())
    }

    /// 插件启用时调用
    async fn on_enable(&self, ctx: &PluginContext) -> anyhow::Result<()> {
        let _ = ctx;
        Ok(())
    }

    /// 插件禁用时调用
    async fn on_disable(&self, ctx: &PluginContext) -> anyhow::Result<()> {
        let _ = ctx;
        Ok(())
    }

    /// 插件卸载时调用（系统关闭阶段）
    async fn on_unload(&self, ctx: &PluginContext) -> anyhow::Result<()> {
        let _ = ctx;
        Ok(())
    }
}

/// 插件上下文
///
/// 提供插件运行时所需的环境和资源。
#[derive(Clone)]
pub struct PluginContext {
    /// 应用状态
    pub app_state: AppState,
    /// 插件配置
    pub config: PluginConfig,
}

impl PluginContext {
    pub fn new(app_state: AppState, config: PluginConfig) -> Self {
        Self { app_state, config }
    }
}
