-- 审计日志表
CREATE TABLE IF NOT EXISTS sys_audit_logs (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id         UUID REFERENCES sys_users(id),
    username        VARCHAR(100),
    action          VARCHAR(100) NOT NULL,          -- 操作类型: create/update/delete/login/logout
    resource_type   VARCHAR(100) NOT NULL,          -- 资源类型: user/role/permission/data_model/plugin
    resource_id     VARCHAR(100),                    -- 资源 ID
    method          VARCHAR(20),                     -- HTTP 方法
    path            VARCHAR(500),                    -- 请求路径
    ip              VARCHAR(50),                     -- 客户端 IP
    user_agent      VARCHAR(500),                    -- User-Agent
    status_code     INTEGER,                         -- 响应状态码
    request_data    JSONB,                           -- 请求数据
    response_data   JSONB,                           -- 响应数据
    duration_ms     INTEGER,                         -- 耗时（毫秒）
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

-- 索引
CREATE INDEX IF NOT EXISTS idx_audit_user_id ON sys_audit_logs(user_id);
CREATE INDEX IF NOT EXISTS idx_audit_action ON sys_audit_logs(action);
CREATE INDEX IF NOT EXISTS idx_audit_resource ON sys_audit_logs(resource_type, resource_id);
CREATE INDEX IF NOT EXISTS idx_audit_created_at ON sys_audit_logs(created_at DESC);
