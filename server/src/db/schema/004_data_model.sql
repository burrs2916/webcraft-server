-- 数据模型引擎表

-- 数据模型表
CREATE TABLE IF NOT EXISTS sys_data_models (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name            VARCHAR(100) NOT NULL,
    code            VARCHAR(100) NOT NULL UNIQUE,
    table_name      VARCHAR(100) NOT NULL UNIQUE,
    description     VARCHAR(255),
    icon            VARCHAR(50),
    sort_order      INTEGER NOT NULL DEFAULT 0,
    status          VARCHAR(20) NOT NULL DEFAULT 'active', -- active / disabled
    enable_list     BOOLEAN NOT NULL DEFAULT true,
    enable_create   BOOLEAN NOT NULL DEFAULT true,
    enable_read     BOOLEAN NOT NULL DEFAULT true,
    enable_update   BOOLEAN NOT NULL DEFAULT true,
    enable_delete   BOOLEAN NOT NULL DEFAULT true,
    enable_export   BOOLEAN NOT NULL DEFAULT false,
    soft_delete     BOOLEAN NOT NULL DEFAULT true,
    created_by      UUID REFERENCES sys_users(id),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ
);

-- 模型字段表
CREATE TABLE IF NOT EXISTS sys_data_model_fields (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    model_id        UUID NOT NULL REFERENCES sys_data_models(id) ON DELETE CASCADE,
    name            VARCHAR(100) NOT NULL,
    code            VARCHAR(100) NOT NULL,
    field_type      VARCHAR(30) NOT NULL DEFAULT 'string', -- string/text/integer/float/boolean/date/datetime/json/uuid
    column_name     VARCHAR(100) NOT NULL,
    label           VARCHAR(100),
    description     VARCHAR(255),
    default_value   VARCHAR(500),
    placeholder     VARCHAR(200),
    sort_order      INTEGER NOT NULL DEFAULT 0,
    required        BOOLEAN NOT NULL DEFAULT false,
    unique_field    BOOLEAN NOT NULL DEFAULT false,
    searchable      BOOLEAN NOT NULL DEFAULT false,
    sortable        BOOLEAN NOT NULL DEFAULT false,
    list_show       BOOLEAN NOT NULL DEFAULT true,
    form_show       BOOLEAN NOT NULL DEFAULT true,
    read_only       BOOLEAN NOT NULL DEFAULT false,
    min_length      INTEGER,
    max_length      INTEGER,
    min_value       NUMERIC,
    max_value       NUMERIC,
    options         JSONB,
    validation      JSONB,
    component_type  VARCHAR(50), -- input/textarea/select/radio/checkbox/datepicker/...
    status          VARCHAR(20) NOT NULL DEFAULT 'active', -- active / disabled
    created_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    deleted_at      TIMESTAMPTZ,
    UNIQUE(model_id, code),
    UNIQUE(model_id, column_name)
);

-- 索引
CREATE INDEX IF NOT EXISTS idx_sys_data_models_code ON sys_data_models(code);
CREATE INDEX IF NOT EXISTS idx_sys_data_models_table_name ON sys_data_models(table_name);
CREATE INDEX IF NOT EXISTS idx_sys_data_models_status ON sys_data_models(status);
CREATE INDEX IF NOT EXISTS idx_sys_data_models_sort_order ON sys_data_models(sort_order);

CREATE INDEX IF NOT EXISTS idx_sys_data_model_fields_model_id ON sys_data_model_fields(model_id);
CREATE INDEX IF NOT EXISTS idx_sys_data_model_fields_code ON sys_data_model_fields(code);
CREATE INDEX IF NOT EXISTS idx_sys_data_model_fields_status ON sys_data_model_fields(status);
CREATE INDEX IF NOT EXISTS idx_sys_data_model_fields_sort_order ON sys_data_model_fields(sort_order);

-- 注释
COMMENT ON TABLE sys_data_models IS '数据模型表';
COMMENT ON COLUMN sys_data_models.id IS '模型ID';
COMMENT ON COLUMN sys_data_models.name IS '模型名称';
COMMENT ON COLUMN sys_data_models.code IS '模型编码（唯一标识）';
COMMENT ON COLUMN sys_data_models.table_name IS '数据库表名';
COMMENT ON COLUMN sys_data_models.description IS '模型描述';
COMMENT ON COLUMN sys_data_models.icon IS '图标';
COMMENT ON COLUMN sys_data_models.sort_order IS '排序号';
COMMENT ON COLUMN sys_data_models.status IS '状态: active/disabled';
COMMENT ON COLUMN sys_data_models.enable_list IS '是否启用列表接口';
COMMENT ON COLUMN sys_data_models.enable_create IS '是否启用创建接口';
COMMENT ON COLUMN sys_data_models.enable_read IS '是否启用详情接口';
COMMENT ON COLUMN sys_data_models.enable_update IS '是否启用更新接口';
COMMENT ON COLUMN sys_data_models.enable_delete IS '是否启用删除接口';
COMMENT ON COLUMN sys_data_models.enable_export IS '是否启用导出接口';
COMMENT ON COLUMN sys_data_models.soft_delete IS '是否启用软删除';

COMMENT ON TABLE sys_data_model_fields IS '数据模型字段表';
COMMENT ON COLUMN sys_data_model_fields.id IS '字段ID';
COMMENT ON COLUMN sys_data_model_fields.model_id IS '模型ID';
COMMENT ON COLUMN sys_data_model_fields.name IS '字段名称';
COMMENT ON COLUMN sys_data_model_fields.code IS '字段编码';
COMMENT ON COLUMN sys_data_model_fields.field_type IS '字段类型: string/text/integer/float/boolean/date/datetime/json/uuid';
COMMENT ON COLUMN sys_data_model_fields.column_name IS '数据库列名';
COMMENT ON COLUMN sys_data_model_fields.label IS '显示标签';
COMMENT ON COLUMN sys_data_model_fields.description IS '字段描述';
COMMENT ON COLUMN sys_data_model_fields.default_value IS '默认值';
COMMENT ON COLUMN sys_data_model_fields.placeholder IS '占位提示';
COMMENT ON COLUMN sys_data_model_fields.sort_order IS '排序号';
COMMENT ON COLUMN sys_data_model_fields.required IS '是否必填';
COMMENT ON COLUMN sys_data_model_fields.unique_field IS '是否唯一';
COMMENT ON COLUMN sys_data_model_fields.searchable IS '是否可搜索';
COMMENT ON COLUMN sys_data_model_fields.sortable IS '是否可排序';
COMMENT ON COLUMN sys_data_model_fields.list_show IS '列表中是否显示';
COMMENT ON COLUMN sys_data_model_fields.form_show IS '表单中是否显示';
COMMENT ON COLUMN sys_data_model_fields.read_only IS '是否只读';
COMMENT ON COLUMN sys_data_model_fields.min_length IS '最小长度';
COMMENT ON COLUMN sys_data_model_fields.max_length IS '最大长度';
COMMENT ON COLUMN sys_data_model_fields.min_value IS '最小值';
COMMENT ON COLUMN sys_data_model_fields.max_value IS '最大值';
COMMENT ON COLUMN sys_data_model_fields.options IS '选项配置（JSON）';
COMMENT ON COLUMN sys_data_model_fields.validation IS '验证规则（JSON）';
COMMENT ON COLUMN sys_data_model_fields.component_type IS '前端组件类型';
COMMENT ON COLUMN sys_data_model_fields.status IS '状态: active/disabled';
