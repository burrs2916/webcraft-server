//! 插件引擎模块
//!
//! 提供插件的注册、加载、生命周期管理等功能。
//!
//! # 插件生命周期
//! 1. **注册** - 系统启动时将插件实例注册到 PluginManager
//! 2. **加载** - `on_load()` 被调用，插件可以注册路由、钩子等
//! 3. **启用** - `on_enable()` 被调用，插件开始提供服务
//! 4. **禁用** - `on_disable()` 被调用，插件停止提供服务
//! 5. **卸载** - `on_unload()` 被调用，插件清理资源
//!
//! # 编写插件
//! 实现 `Plugin` trait 并在系统启动时注册即可。

pub mod plugin;
pub mod manager;

pub use plugin::{Plugin, PluginInfo, PluginConfig, PluginContext};
pub use manager::PluginManager;
