-- RBAC 权限系统表

-- 角色表
CREATE TABLE IF NOT EXISTS sys_roles (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        VARCHAR(50) NOT NULL UNIQUE,
    code        VARCHAR(50) NOT NULL UNIQUE,
    description VARCHAR(255),
    sort_order  INTEGER NOT NULL DEFAULT 0,
    status      VARCHAR(20) NOT NULL DEFAULT 'active', -- active / disabled
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at  TIMESTAMPTZ
);

-- 权限表
CREATE TABLE IF NOT EXISTS sys_permissions (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        VARCHAR(100) NOT NULL,
    code        VARCHAR(100) NOT NULL UNIQUE,
    description VARCHAR(255),
    type        VARCHAR(20) NOT NULL DEFAULT 'api', -- api / menu / button
    parent_id   UUID REFERENCES sys_permissions(id) ON DELETE SET NULL,
    sort_order  INTEGER NOT NULL DEFAULT 0,
    status      VARCHAR(20) NOT NULL DEFAULT 'active', -- active / disabled
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at  TIMESTAMPTZ
);

-- 用户-角色关联表
CREATE TABLE IF NOT EXISTS sys_user_roles (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    user_id     UUID NOT NULL REFERENCES sys_users(id) ON DELETE CASCADE,
    role_id     UUID NOT NULL REFERENCES sys_roles(id) ON DELETE CASCADE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(user_id, role_id)
);

-- 角色-权限关联表
CREATE TABLE IF NOT EXISTS sys_role_permissions (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    role_id         UUID NOT NULL REFERENCES sys_roles(id) ON DELETE CASCADE,
    permission_id   UUID NOT NULL REFERENCES sys_permissions(id) ON DELETE CASCADE,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE(role_id, permission_id)
);

-- 索引
CREATE INDEX IF NOT EXISTS idx_sys_roles_code ON sys_roles(code);
CREATE INDEX IF NOT EXISTS idx_sys_roles_status ON sys_roles(status);
CREATE INDEX IF NOT EXISTS idx_sys_permissions_code ON sys_permissions(code);
CREATE INDEX IF NOT EXISTS idx_sys_permissions_type ON sys_permissions(type);
CREATE INDEX IF NOT EXISTS idx_sys_permissions_parent_id ON sys_permissions(parent_id);
CREATE INDEX IF NOT EXISTS idx_sys_user_roles_user_id ON sys_user_roles(user_id);
CREATE INDEX IF NOT EXISTS idx_sys_user_roles_role_id ON sys_user_roles(role_id);
CREATE INDEX IF NOT EXISTS idx_sys_role_permissions_role_id ON sys_role_permissions(role_id);
CREATE INDEX IF NOT EXISTS idx_sys_role_permissions_permission_id ON sys_role_permissions(permission_id);

-- 注释
COMMENT ON TABLE sys_roles IS '系统角色表';
COMMENT ON COLUMN sys_roles.id IS '角色ID';
COMMENT ON COLUMN sys_roles.name IS '角色名称';
COMMENT ON COLUMN sys_roles.code IS '角色编码（唯一标识）';
COMMENT ON COLUMN sys_roles.description IS '角色描述';
COMMENT ON COLUMN sys_roles.sort_order IS '排序号';
COMMENT ON COLUMN sys_roles.status IS '状态: active/disabled';

COMMENT ON TABLE sys_permissions IS '系统权限表';
COMMENT ON COLUMN sys_permissions.id IS '权限ID';
COMMENT ON COLUMN sys_permissions.name IS '权限名称';
COMMENT ON COLUMN sys_permissions.code IS '权限编码（唯一标识，如 user:create）';
COMMENT ON COLUMN sys_permissions.description IS '权限描述';
COMMENT ON COLUMN sys_permissions.type IS '权限类型: api/menu/button';
COMMENT ON COLUMN sys_permissions.parent_id IS '父权限ID（树形结构）';
COMMENT ON COLUMN sys_permissions.sort_order IS '排序号';
COMMENT ON COLUMN sys_permissions.status IS '状态: active/disabled';

COMMENT ON TABLE sys_user_roles IS '用户-角色关联表';
COMMENT ON TABLE sys_role_permissions IS '角色-权限关联表';

-- 初始化超级管理员角色
INSERT INTO sys_roles (name, code, description, sort_order, status)
VALUES ('超级管理员', 'super_admin', '拥有系统所有权限', 0, 'active')
ON CONFLICT (code) DO NOTHING;

-- 初始化普通用户角色
INSERT INTO sys_roles (name, code, description, sort_order, status)
VALUES ('普通用户', 'user', '普通用户角色，拥有基本权限', 100, 'active')
ON CONFLICT (code) DO NOTHING;
