//! 文件存储引擎
//!
//! 提供文件上传、下载、删除等操作，支持本地存储。
//! 后续可扩展为 OSS、S3 等云存储。

use std::path::PathBuf;

use tokio::fs;
use tracing::{debug, info, warn};
use uuid::Uuid;

/// 存储类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageType {
    Local,
}

impl StorageType {
    pub fn as_str(&self) -> &'static str {
        match self {
            StorageType::Local => "local",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "local" => StorageType::Local,
            _ => StorageType::Local,
        }
    }
}

/// 文件存储引擎
pub struct StorageEngine {
    /// 本地存储根目录
    pub local_root: PathBuf,
    /// 访问 URL 前缀
    pub public_url_prefix: String,
}

impl StorageEngine {
    /// 创建存储引擎
    pub fn new(local_root: impl Into<PathBuf>, public_url_prefix: &str) -> Self {
        Self {
            local_root: local_root.into(),
            public_url_prefix: public_url_prefix.to_string(),
        }
    }

    /// 保存文件到本地存储
    ///
    /// 返回 (storage_name, relative_path, size)
    pub async fn save_local(
        &self,
        original_name: &str,
        data: &[u8],
    ) -> anyhow::Result<(String, String, i64)> {
        // 生成存储文件名（UUID + 扩展名）
        let ext = Self::get_extension(original_name);
        let storage_name = format!("{}{}", Uuid::new_v4().to_string().replace('-', ""), ext);

        // 按日期分目录
        let now = chrono::Local::now();
        let date_dir = now.format("%Y/%m/%d").to_string();
        let relative_path = format!("{}/{}", date_dir, storage_name);

        // 确保目录存在
        let full_dir = self.local_root.join(&date_dir);
        fs::create_dir_all(&full_dir).await?;

        // 写入文件
        let full_path = self.local_root.join(&relative_path);
        fs::write(&full_path, data).await?;

        let size = data.len() as i64;

        debug!("文件保存成功: {} ({} bytes)", relative_path, size);

        Ok((storage_name, relative_path, size))
    }

    /// 读取文件内容
    pub async fn read_local(&self, relative_path: &str) -> anyhow::Result<Vec<u8>> {
        let full_path = self.local_root.join(relative_path);

        if !full_path.exists() {
            return Err(anyhow::anyhow!("文件不存在: {}", relative_path));
        }

        let data = fs::read(&full_path).await?;
        Ok(data)
    }

    /// 删除文件
    pub async fn delete_local(&self, relative_path: &str) -> anyhow::Result<()> {
        let full_path = self.local_root.join(relative_path);

        if full_path.exists() {
            fs::remove_file(&full_path).await?;
            info!("文件已删除: {}", relative_path);
        }

        Ok(())
    }

    /// 生成访问 URL
    pub fn public_url(&self, relative_path: &str) -> String {
        format!(
            "{}/{}",
            self.public_url_prefix.trim_end_matches('/'),
            relative_path
        )
    }

    /// 计算文件 MD5
    pub fn md5(data: &[u8]) -> String {
        use md5::{Digest, Md5};
        let mut hasher = Md5::new();
        hasher.update(data);
        let result = hasher.finalize();
        format!("{:x}", result)
    }

    /// 获取文件扩展名（包含点号）
    fn get_extension(filename: &str) -> String {
        std::path::Path::new(filename)
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| format!(".{}", e.to_lowercase()))
            .unwrap_or_default()
    }

    /// 检查文件扩展名是否在允许列表中
    pub fn is_allowed_extension(filename: &str, allowed: &[&str]) -> bool {
        let ext = Self::get_extension(filename).to_lowercase();
        if ext.is_empty() {
            return false;
        }
        allowed
            .iter()
            .any(|a| format!(".{}", a.to_lowercase()) == ext)
    }

    /// 检查文件大小是否超限
    pub fn check_size(size: u64, max_size_mb: u64) -> bool {
        size <= max_size_mb * 1024 * 1024
    }

    /// 从 MIME 类型推断扩展名
    pub fn mime_to_extension(mime: &str) -> &'static str {
        match mime {
            "image/jpeg" => ".jpg",
            "image/png" => ".png",
            "image/gif" => ".gif",
            "image/webp" => ".webp",
            "image/svg+xml" => ".svg",
            "application/pdf" => ".pdf",
            "application/zip" => ".zip",
            "text/plain" => ".txt",
            "application/json" => ".json",
            _ => "",
        }
    }
}
