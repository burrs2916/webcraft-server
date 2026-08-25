//! 业务引擎层
//!
//! M1 阶段：占位模块，后续逐步实现：
//! - RBAC 权限引擎
//! - 数据模型引擎
//! - 钩子/事件系统
//! - 插件引擎

pub mod data_model;
pub mod hook;
pub mod rbac;
pub mod storage;
