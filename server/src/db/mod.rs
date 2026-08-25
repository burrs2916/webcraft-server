//! 数据库模块
//!
//! 提供 PostgreSQL 连接池、数据库迁移和种子数据初始化能力。

pub mod migration;
pub mod pool;
pub mod seeder;

pub use pool::DbPool;
