-- 用户表
CREATE TABLE IF NOT EXISTS sys_users (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    username        VARCHAR(50) NOT NULL UNIQUE,
    email           VARCHAR(255) UNIQUE,
    password_hash   VARCHAR(255) NOT NULL,
    nickname        VARCHAR(100),
    avatar          VARCHAR(500),
    status          VARCHAR(20) NOT NULL DEFAULT 'active', -- active / disabled / locked
    last_login_at   TIMESTAMPTZ,
    last_login_ip   VARCHAR(50),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ
);

-- 索引
CREATE INDEX IF NOT EXISTS idx_sys_users_username ON sys_users(username);
CREATE INDEX IF NOT EXISTS idx_sys_users_email ON sys_users(email);
CREATE INDEX IF NOT EXISTS idx_sys_users_status ON sys_users(status);
CREATE INDEX IF NOT EXISTS idx_sys_users_created_at ON sys_users(created_at);

-- 注释
COMMENT ON TABLE sys_users IS '系统用户表';
COMMENT ON COLUMN sys_users.id IS '用户ID';
COMMENT ON COLUMN sys_users.username IS '用户名';
COMMENT ON COLUMN sys_users.email IS '邮箱';
COMMENT ON COLUMN sys_users.password_hash IS '密码哈希（Argon2）';
COMMENT ON COLUMN sys_users.nickname IS '昵称';
COMMENT ON COLUMN sys_users.avatar IS '头像URL';
COMMENT ON COLUMN sys_users.status IS '状态: active/disabled/locked';
COMMENT ON COLUMN sys_users.last_login_at IS '最后登录时间';
COMMENT ON COLUMN sys_users.last_login_ip IS '最后登录IP';
COMMENT ON COLUMN sys_users.created_at IS '创建时间';
COMMENT ON COLUMN sys_users.updated_at IS '更新时间';
COMMENT ON COLUMN sys_users.deleted_at IS '删除时间（软删除）';
