-- 001: 初始化系统表
-- M1 骨架阶段：系统设置 + 路由配置

-- 系统设置表
CREATE TABLE IF NOT EXISTS sys_settings (
    id              BIGSERIAL PRIMARY KEY,
    key             VARCHAR(100) NOT NULL UNIQUE,
    value           TEXT,
    value_type      VARCHAR(20) NOT NULL DEFAULT 'string', -- string / int / bool / json
    description     VARCHAR(255),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_sys_settings_key ON sys_settings(key);

-- 动态路由配置表
CREATE TABLE IF NOT EXISTS sys_routes (
    id              BIGSERIAL PRIMARY KEY,
    path            VARCHAR(500) NOT NULL,
    method          VARCHAR(10) NOT NULL DEFAULT 'GET', -- GET / POST / PUT / DELETE / PATCH / OPTIONS
    handler         VARCHAR(100) NOT NULL,              -- handler 标识，如 "health.check"
    auth_required   BOOLEAN NOT NULL DEFAULT FALSE,
    permission_key  VARCHAR(100),                        -- 所需权限 key
    rate_limit      VARCHAR(50),                         -- 限流配置，如 "100/min"
    cache_ttl       INTEGER,                             -- 响应缓存时间（秒）
    enabled         BOOLEAN NOT NULL DEFAULT TRUE,
    sort_order      INTEGER NOT NULL DEFAULT 0,          -- 排序（越小越靠前）
    description     VARCHAR(255),                         -- 路由说明
    config_json     JSONB,                               -- handler 自定义配置
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_sys_routes_method_path ON sys_routes(method, path);
CREATE INDEX IF NOT EXISTS idx_sys_routes_enabled ON sys_routes(enabled);
CREATE INDEX IF NOT EXISTS idx_sys_routes_handler ON sys_routes(handler);

COMMENT ON TABLE sys_routes IS '动态路由配置表 - 所有 API 路由从这里读取，不是写死在代码里';
COMMENT ON COLUMN sys_routes.handler IS '路由绑定的 handler 名称，格式: "模块名.方法名"';

-- 自动更新 updated_at 触发器函数
CREATE OR REPLACE FUNCTION update_updated_at_column()
RETURNS TRIGGER AS $$
BEGIN
    NEW.updated_at = NOW();
    RETURN NEW;
END;
$$ language 'plpgsql';

-- sys_settings updated_at 触发器
DROP TRIGGER IF EXISTS trg_sys_settings_updated_at ON sys_settings;
CREATE TRIGGER trg_sys_settings_updated_at
    BEFORE UPDATE ON sys_settings
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();

-- sys_routes updated_at 触发器
DROP TRIGGER IF EXISTS trg_sys_routes_updated_at ON sys_routes;
CREATE TRIGGER trg_sys_routes_updated_at
    BEFORE UPDATE ON sys_routes
    FOR EACH ROW
    EXECUTE FUNCTION update_updated_at_column();

-- 插入默认设置
INSERT INTO sys_settings (key, value, value_type, description) VALUES
    ('site.name', 'WebCraft Site', 'string', '站点名称'),
    ('site.version', '1.0.0', 'string', '站点版本'),
    ('system.initialized', 'true', 'bool', '系统是否已初始化')
ON CONFLICT (key) DO NOTHING;

-- 插入默认路由（M1 骨架阶段：healthz + 静态文件）
INSERT INTO sys_routes (path, method, handler, auth_required, enabled, sort_order, description) VALUES
    ('/healthz',   'GET',  'health.check',  false, true,  0, '健康检查'),
    ('/',          'GET',  'static.serve',  false, true,  99, '静态文件服务（兜底）')
ON CONFLICT DO NOTHING;
