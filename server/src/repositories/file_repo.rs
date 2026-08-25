//! 文件仓库
//!
//! 封装文件相关的数据库操作。

use uuid::Uuid;

use crate::db::DbPool;
use crate::models::file_model::FileEntity;

/// 文件仓库
pub struct FileRepository;

impl FileRepository {
    /// 根据 ID 查找文件
    pub async fn find_by_id(
        pool: &DbPool,
        file_id: Uuid,
    ) -> anyhow::Result<Option<FileEntity>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, storage_name, path, size, mime_type, extension, md5,
                        storage_type, url, uploader_id, uploader_name, status,
                        created_at, updated_at, deleted_at
                 FROM sys_files
                 WHERE id = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&file_id],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(FileEntity::from_row(&rows[0])))
        }
    }

    /// 根据 MD5 查找文件（用于秒传）
    pub async fn find_by_md5(
        pool: &DbPool,
        md5: &str,
    ) -> anyhow::Result<Option<FileEntity>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, storage_name, path, size, mime_type, extension, md5,
                        storage_type, url, uploader_id, uploader_name, status,
                        created_at, updated_at, deleted_at
                 FROM sys_files
                 WHERE md5 = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&md5],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(FileEntity::from_row(&rows[0])))
        }
    }

    /// 创建文件记录
    #[allow(clippy::too_many_arguments)]
    pub async fn create(
        pool: &DbPool,
        name: &str,
        storage_name: &str,
        path: &str,
        size: i64,
        mime_type: Option<&str>,
        extension: Option<&str>,
        md5: Option<&str>,
        storage_type: &str,
        url: Option<&str>,
        uploader_id: Option<Uuid>,
        uploader_name: Option<&str>,
    ) -> anyhow::Result<FileEntity> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "INSERT INTO sys_files 
                    (name, storage_name, path, size, mime_type, extension, md5,
                     storage_type, url, uploader_id, uploader_name)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
                 RETURNING id, name, storage_name, path, size, mime_type, extension, md5,
                           storage_type, url, uploader_id, uploader_name, status,
                           created_at, updated_at, deleted_at",
                &[
                    &name,
                    &storage_name,
                    &path,
                    &size,
                    &mime_type,
                    &extension,
                    &md5,
                    &storage_type,
                    &url,
                    &uploader_id,
                    &uploader_name,
                ],
            )
            .await?;

        Ok(FileEntity::from_row(&row))
    }

    /// 分页查询文件列表
    pub async fn list(
        pool: &DbPool,
        page: u64,
        page_size: u64,
        keyword: Option<&str>,
        uploader_id: Option<Uuid>,
        storage_type: Option<&str>,
    ) -> anyhow::Result<(Vec<FileEntity>, u64)> {
        // 使用字符串拼接构建 WHERE（管理员后台查询，已有权限控制）
        let mut conditions = vec!["deleted_at IS NULL".to_string()];

        if let Some(kw) = keyword {
            if !kw.is_empty() {
                let safe_kw = kw.replace('\'', "''");
                conditions.push(format!("name ILIKE '%{}%'", safe_kw));
            }
        }

        if let Some(uid) = uploader_id {
            conditions.push(format!("uploader_id = '{}'", uid));
        }

        if let Some(st) = storage_type {
            let safe_st = st.replace('\'', "''");
            conditions.push(format!("storage_type = '{}'", safe_st));
        }

        let where_clause = conditions.join(" AND ");
        let offset = (page.saturating_sub(1)) * page_size;

        // 查询总数
        let count_sql = format!("SELECT COUNT(*) FROM sys_files WHERE {}", where_clause);
        let conn = pool.get().get().await?;
        let count_row = conn.query_one(&count_sql, &[]).await?;
        let total: i64 = count_row.get(0);

        // 查询数据
        let data_sql = format!(
            "SELECT id, name, storage_name, path, size, mime_type, extension, md5,
                    storage_type, url, uploader_id, uploader_name, status,
                    created_at, updated_at, deleted_at
             FROM sys_files
             WHERE {}
             ORDER BY created_at DESC
             LIMIT {} OFFSET {}",
            where_clause, page_size, offset
        );

        let rows = conn.query(&data_sql, &[]).await?;
        let items: Vec<FileEntity> = rows.iter().map(FileEntity::from_row).collect();

        Ok((items, total as u64))
    }

    /// 删除文件（软删除）
    pub async fn delete(
        pool: &DbPool,
        file_id: Uuid,
    ) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let result = conn
            .execute(
                "UPDATE sys_files SET deleted_at = NOW(), updated_at = NOW(), status = 'deleted'
                 WHERE id = $1 AND deleted_at IS NULL",
                &[&file_id],
            )
            .await?;

        Ok(result > 0)
    }
}
