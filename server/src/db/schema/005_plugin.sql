-- 插件管理表
CREATE TABLE IF NOT EXISTS sys_plugins (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    code            VARCHAR(100) NOT NULL UNIQUE,          -- 插件唯一标识
    name            VARCHAR(100) NOT NULL,                  -- 插件名称
    version         VARCHAR(50) NOT NULL,                   -- 插件版本
    description     VARCHAR(255),                           -- 插件描述
    author          VARCHAR(100),                           -- 作者
    icon            VARCHAR(50),                            -- 图标
    enabled         BOOLEAN NOT NULL DEFAULT false,         -- 是否启用
    settings        JSONB NOT NULL DEFAULT '{}',            -- 插件配置
    sort_order      INTEGER NOT NULL DEFAULT 0,             -- 排序
    status          VARCHAR(20) NOT NULL DEFAULT 'active',  -- active / disabled
    installed_at    TIMESTAMPTZ,                            -- 安装时间
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ
);

-- 索引
CREATE INDEX IF NOT EXISTS idx_plugins_code ON sys_plugins(code);
CREATE INDEX IF NOT EXISTS idx_plugins_enabled ON sys_plugins(enabled);
