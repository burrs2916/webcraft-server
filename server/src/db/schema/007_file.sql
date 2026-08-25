-- 文件表
CREATE TABLE IF NOT EXISTS sys_files (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name            VARCHAR(255) NOT NULL,             -- 原始文件名
    storage_name    VARCHAR(255) NOT NULL,             -- 存储文件名
    path            VARCHAR(500) NOT NULL,             -- 存储路径
    size            BIGINT NOT NULL,                   -- 文件大小（字节）
    mime_type       VARCHAR(100),                       -- MIME 类型
    extension       VARCHAR(20),                        -- 文件扩展名
    md5             VARCHAR(32),                        -- MD5 哈希
    storage_type    VARCHAR(20) NOT NULL DEFAULT 'local', -- 存储类型: local/oss/s3
    url             VARCHAR(500),                       -- 访问 URL
    uploader_id     UUID REFERENCES sys_users(id),      -- 上传者 ID
    uploader_name   VARCHAR(100),                       -- 上传者名称
    status          VARCHAR(20) NOT NULL DEFAULT 'active', -- active/deleted
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ
);

-- 索引
CREATE INDEX IF NOT EXISTS idx_files_md5 ON sys_files(md5);
CREATE INDEX IF NOT EXISTS idx_files_uploader ON sys_files(uploader_id);
CREATE INDEX IF NOT EXISTS idx_files_created_at ON sys_files(created_at DESC);
