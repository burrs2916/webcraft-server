//! 插件管理器
//!
//! 负责插件的注册、加载、启用/禁用和生命周期管理。

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::RwLock;
use tracing::{info, warn};

use super::plugin::{Plugin, PluginConfig, PluginContext, PluginInfo};
use crate::state::AppState;

/// 插件管理器
pub struct PluginManager {
    /// 已注册的插件（code -> Plugin）
    plugins: RwLock<HashMap<String, Arc<dyn Plugin>>>,
    /// 插件状态（code -> 配置）
    configs: RwLock<HashMap<String, PluginConfig>>,
}

impl PluginManager {
    /// 创建插件管理器
    pub fn new() -> Self {
        Self {
            plugins: RwLock::new(HashMap::new()),
            configs: RwLock::new(HashMap::new()),
        }
    }

    /// 创建一个未初始化的插件管理器（占位用）
    pub fn new_uninit() -> Self {
        Self::new()
    }

    /// 注册插件
    pub async fn register(&self, plugin: Arc<dyn Plugin>) {
        let info = plugin.info();
        let code = info.code.clone();

        let mut plugins = self.plugins.write().await;
        if plugins.contains_key(&code) {
            warn!("插件已存在，跳过注册: {}", code);
            return;
        }

        info!("注册插件: {} v{}", info.name, info.version);
        plugins.insert(code, plugin);
    }

    /// 加载所有已注册的插件（系统启动时调用）
    pub async fn load_all(&self, app_state: &AppState) -> anyhow::Result<()> {
        let plugins = self.plugins.read().await;
        let configs = self.configs.read().await;

        for (code, plugin) in plugins.iter() {
            let config = configs.get(code).cloned().unwrap_or_else(|| PluginConfig {
                enabled: true,
                settings: serde_json::json!({}),
            });

            let ctx = PluginContext::new(app_state.clone(), config.clone());

            match plugin.on_load(&ctx).await {
                Ok(_) => {
                    info!("插件加载成功: {}", code);
                }
                Err(e) => {
                    warn!("插件加载失败: {} - {}", code, e);
                }
            }

            // 如果配置为启用，则自动启用
            if config.enabled {
                match plugin.on_enable(&ctx).await {
                    Ok(_) => {
                        info!("插件已启用: {}", code);
                    }
                    Err(e) => {
                        warn!("插件启用失败: {} - {}", code, e);
                    }
                }
            }
        }

        Ok(())
    }

    /// 启用插件
    pub async fn enable(&self, code: &str, app_state: &AppState) -> anyhow::Result<()> {
        let plugins = self.plugins.read().await;
        let plugin = plugins
            .get(code)
            .ok_or_else(|| anyhow::anyhow!("插件不存在: {}", code))?;

        let mut configs = self.configs.write().await;
        let config = configs
            .entry(code.to_string())
            .or_insert_with(|| PluginConfig {
                enabled: false,
                settings: serde_json::json!({}),
            });

        if config.enabled {
            return Ok(()); // 已启用
        }

        let ctx = PluginContext::new(app_state.clone(), config.clone());
        plugin.on_enable(&ctx).await?;
        config.enabled = true;

        info!("插件已启用: {}", code);
        Ok(())
    }

    /// 禁用插件
    pub async fn disable(&self, code: &str, app_state: &AppState) -> anyhow::Result<()> {
        let plugins = self.plugins.read().await;
        let plugin = plugins
            .get(code)
            .ok_or_else(|| anyhow::anyhow!("插件不存在: {}", code))?;

        let mut configs = self.configs.write().await;
        let config = configs
            .get_mut(code)
            .ok_or_else(|| anyhow::anyhow!("插件配置不存在: {}", code))?;

        if !config.enabled {
            return Ok(()); // 已禁用
        }

        let ctx = PluginContext::new(app_state.clone(), config.clone());
        plugin.on_disable(&ctx).await?;
        config.enabled = false;

        info!("插件已禁用: {}", code);
        Ok(())
    }

    /// 获取所有插件信息
    pub async fn list_plugins(&self) -> Vec<PluginInfo> {
        let plugins = self.plugins.read().await;
        plugins.values().map(|p| p.info().clone()).collect()
    }

    /// 获取插件状态
    pub async fn get_plugin_status(&self, code: &str) -> Option<PluginConfig> {
        let configs = self.configs.read().await;
        configs.get(code).cloned()
    }

    /// 检查插件是否启用
    pub async fn is_enabled(&self, code: &str) -> bool {
        let configs = self.configs.read().await;
        configs.get(code).map(|c| c.enabled).unwrap_or(false)
    }

    /// 更新插件配置
    pub async fn update_config(
        &self,
        code: &str,
        settings: serde_json::Value,
    ) -> anyhow::Result<()> {
        let mut configs = self.configs.write().await;
        let config = configs
            .get_mut(code)
            .ok_or_else(|| anyhow::anyhow!("插件不存在: {}", code))?;

        config.settings = settings;
        Ok(())
    }

    /// 获取插件实例（仅供内部使用）
    pub async fn get_plugin(&self, code: &str) -> Option<Arc<dyn Plugin>> {
        let plugins = self.plugins.read().await;
        plugins.get(code).cloned()
    }
}

impl Default for PluginManager {
    fn default() -> Self {
        Self::new()
    }
}
