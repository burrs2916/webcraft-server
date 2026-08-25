//! 数据模型仓库
//!
//! 封装数据模型和字段的数据库操作。

use uuid::Uuid;

use crate::db::DbPool;
use crate::models::data_model::{DataModel, DataModelField};

/// 数据模型仓库
pub struct DataModelRepository;

impl DataModelRepository {
    /// 根据 ID 查找模型
    pub async fn find_by_id(pool: &DbPool, model_id: Uuid) -> anyhow::Result<Option<DataModel>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, code, table_name, description, icon, sort_order, status,
                        enable_list, enable_create, enable_read, enable_update, enable_delete,
                        enable_export, soft_delete, created_by, created_at, updated_at, deleted_at
                 FROM sys_data_models
                 WHERE id = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&model_id],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(DataModel::from_row(&rows[0])))
        }
    }

    /// 根据编码查找模型
    pub async fn find_by_code(pool: &DbPool, code: &str) -> anyhow::Result<Option<DataModel>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, code, table_name, description, icon, sort_order, status,
                        enable_list, enable_create, enable_read, enable_update, enable_delete,
                        enable_export, soft_delete, created_by, created_at, updated_at, deleted_at
                 FROM sys_data_models
                 WHERE code = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&code],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(DataModel::from_row(&rows[0])))
        }
    }

    /// 获取所有模型列表
    pub async fn list_all(pool: &DbPool) -> anyhow::Result<Vec<DataModel>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, name, code, table_name, description, icon, sort_order, status,
                        enable_list, enable_create, enable_read, enable_update, enable_delete,
                        enable_export, soft_delete, created_by, created_at, updated_at, deleted_at
                 FROM sys_data_models
                 WHERE deleted_at IS NULL
                 ORDER BY sort_order ASC, id ASC",
                &[],
            )
            .await?;

        Ok(rows.iter().map(DataModel::from_row).collect())
    }

    /// 创建数据模型
    pub async fn create(
        pool: &DbPool,
        name: &str,
        code: &str,
        table_name: &str,
        description: Option<&str>,
        icon: Option<&str>,
        sort_order: Option<i32>,
        soft_delete: Option<bool>,
        created_by: Option<Uuid>,
    ) -> anyhow::Result<DataModel> {
        let sort = sort_order.unwrap_or(0);
        let soft_del = soft_delete.unwrap_or(true);

        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "INSERT INTO sys_data_models 
                    (name, code, table_name, description, icon, sort_order, soft_delete, created_by)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                 RETURNING id, name, code, table_name, description, icon, sort_order, status,
                           enable_list, enable_create, enable_read, enable_update, enable_delete,
                           enable_export, soft_delete, created_by, created_at, updated_at, deleted_at",
                &[&name, &code, &table_name, &description, &icon, &sort, &soft_del, &created_by],
            )
            .await?;

        Ok(DataModel::from_row(&row))
    }

    /// 更新数据模型
    pub async fn update(
        pool: &DbPool,
        model_id: Uuid,
        name: Option<&str>,
        description: Option<&str>,
        icon: Option<&str>,
        sort_order: Option<i32>,
        status: Option<&str>,
        enable_list: Option<bool>,
        enable_create: Option<bool>,
        enable_read: Option<bool>,
        enable_update: Option<bool>,
        enable_delete: Option<bool>,
        enable_export: Option<bool>,
    ) -> anyhow::Result<Option<DataModel>> {
        // 先获取当前模型
        let current = match Self::find_by_id(pool, model_id).await? {
            Some(m) => m,
            None => return Ok(None),
        };

        let new_name = name.unwrap_or(&current.name);
        let new_desc = description.or(current.description.as_deref());
        let new_icon = icon.or(current.icon.as_deref());
        let new_sort = sort_order.unwrap_or(current.sort_order);
        let new_status = status.unwrap_or(&current.status);
        let new_enable_list = enable_list.unwrap_or(current.enable_list);
        let new_enable_create = enable_create.unwrap_or(current.enable_create);
        let new_enable_read = enable_read.unwrap_or(current.enable_read);
        let new_enable_update = enable_update.unwrap_or(current.enable_update);
        let new_enable_delete = enable_delete.unwrap_or(current.enable_delete);
        let new_enable_export = enable_export.unwrap_or(current.enable_export);

        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "UPDATE sys_data_models 
                 SET name = $1, description = $2, icon = $3, sort_order = $4, status = $5,
                     enable_list = $6, enable_create = $7, enable_read = $8, enable_update = $9,
                     enable_delete = $10, enable_export = $11, updated_at = NOW()
                 WHERE id = $12 AND deleted_at IS NULL
                 RETURNING id, name, code, table_name, description, icon, sort_order, status,
                           enable_list, enable_create, enable_read, enable_update, enable_delete,
                           enable_export, soft_delete, created_by, created_at, updated_at, deleted_at",
                &[
                    &new_name, &new_desc, &new_icon, &new_sort, &new_status,
                    &new_enable_list, &new_enable_create, &new_enable_read, &new_enable_update,
                    &new_enable_delete, &new_enable_export, &model_id,
                ],
            )
            .await?;

        Ok(Some(DataModel::from_row(&row)))
    }

    /// 删除模型（软删除）
    pub async fn delete(pool: &DbPool, model_id: Uuid) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let result = conn
            .execute(
                "UPDATE sys_data_models SET deleted_at = NOW(), updated_at = NOW()
                 WHERE id = $1 AND deleted_at IS NULL",
                &[&model_id],
            )
            .await?;

        Ok(result > 0)
    }

    /// 检查模型编码是否已存在
    pub async fn code_exists(pool: &DbPool, code: &str) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "SELECT COUNT(*) FROM sys_data_models WHERE code = $1 AND deleted_at IS NULL",
                &[&code],
            )
            .await?;
        let count: i64 = row.get(0);
        Ok(count > 0)
    }

    /// 检查表名是否已存在
    pub async fn table_name_exists(pool: &DbPool, table_name: &str) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "SELECT COUNT(*) FROM sys_data_models WHERE table_name = $1 AND deleted_at IS NULL",
                &[&table_name],
            )
            .await?;
        let count: i64 = row.get(0);
        Ok(count > 0)
    }

    /// 获取模型的字段列表
    pub async fn get_model_fields(
        pool: &DbPool,
        model_id: Uuid,
    ) -> anyhow::Result<Vec<DataModelField>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, model_id, name, code, field_type, column_name, label, description,
                        default_value, placeholder, sort_order, required, unique_field,
                        searchable, sortable, list_show, form_show, read_only,
                        min_length, max_length, options, validation, component_type,
                        status, created_at, updated_at, deleted_at
                 FROM sys_data_model_fields
                 WHERE model_id = $1 AND deleted_at IS NULL
                 ORDER BY sort_order ASC, id ASC",
                &[&model_id],
            )
            .await?;

        Ok(rows.iter().map(DataModelField::from_row).collect())
    }

    /// 添加字段
    pub async fn add_field(
        pool: &DbPool,
        model_id: Uuid,
        name: &str,
        code: &str,
        field_type: &str,
        column_name: &str,
        label: Option<&str>,
        description: Option<&str>,
        default_value: Option<&str>,
        placeholder: Option<&str>,
        sort_order: Option<i32>,
        required: Option<bool>,
        unique_field: Option<bool>,
        searchable: Option<bool>,
        sortable: Option<bool>,
        list_show: Option<bool>,
        form_show: Option<bool>,
        read_only: Option<bool>,
        min_length: Option<i32>,
        max_length: Option<i32>,
        options: Option<&serde_json::Value>,
        validation: Option<&serde_json::Value>,
        component_type: Option<&str>,
    ) -> anyhow::Result<DataModelField> {
        let sort = sort_order.unwrap_or(0);
        let req = required.unwrap_or(false);
        let uniq = unique_field.unwrap_or(false);
        let search = searchable.unwrap_or(false);
        let sortable_flag = sortable.unwrap_or(false);
        let list = list_show.unwrap_or(true);
        let form = form_show.unwrap_or(true);
        let ro = read_only.unwrap_or(false);

        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "INSERT INTO sys_data_model_fields 
                    (model_id, name, code, field_type, column_name, label, description,
                     default_value, placeholder, sort_order, required, unique_field,
                     searchable, sortable, list_show, form_show, read_only,
                     min_length, max_length, options, validation, component_type)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                         $13, $14, $15, $16, $17, $18, $19, $20, $21, $22)
                 RETURNING id, model_id, name, code, field_type, column_name, label, description,
                           default_value, placeholder, sort_order, required, unique_field,
                           searchable, sortable, list_show, form_show, read_only,
                           min_length, max_length, options, validation, component_type,
                           status, created_at, updated_at, deleted_at",
                &[
                    &model_id,
                    &name,
                    &code,
                    &field_type,
                    &column_name,
                    &label,
                    &description,
                    &default_value,
                    &placeholder,
                    &sort,
                    &req,
                    &uniq,
                    &search,
                    &sortable_flag,
                    &list,
                    &form,
                    &ro,
                    &min_length,
                    &max_length,
                    &options,
                    &validation,
                    &component_type,
                ],
            )
            .await?;

        Ok(DataModelField::from_row(&row))
    }

    /// 更新字段
    pub async fn update_field(
        pool: &DbPool,
        field_id: Uuid,
        name: Option<&str>,
        label: Option<&str>,
        description: Option<&str>,
        default_value: Option<&str>,
        placeholder: Option<&str>,
        sort_order: Option<i32>,
        required: Option<bool>,
        searchable: Option<bool>,
        sortable: Option<bool>,
        list_show: Option<bool>,
        form_show: Option<bool>,
        read_only: Option<bool>,
        min_length: Option<i32>,
        max_length: Option<i32>,
        options: Option<&serde_json::Value>,
        validation: Option<&serde_json::Value>,
        component_type: Option<&str>,
        status: Option<&str>,
    ) -> anyhow::Result<Option<DataModelField>> {
        // 先获取当前字段
        let current = match Self::find_field_by_id(pool, field_id).await? {
            Some(f) => f,
            None => return Ok(None),
        };

        let new_name = name.unwrap_or(&current.name);
        let new_label = label.or(current.label.as_deref());
        let new_desc = description.or(current.description.as_deref());
        let new_default = default_value.or(current.default_value.as_deref());
        let new_placeholder = placeholder.or(current.placeholder.as_deref());
        let new_sort = sort_order.unwrap_or(current.sort_order);
        let new_required = required.unwrap_or(current.required);
        let new_searchable = searchable.unwrap_or(current.searchable);
        let new_sortable = sortable.unwrap_or(current.sortable);
        let new_list_show = list_show.unwrap_or(current.list_show);
        let new_form_show = form_show.unwrap_or(current.form_show);
        let new_read_only = read_only.unwrap_or(current.read_only);
        let new_min_length = min_length.or(current.min_length);
        let new_max_length = max_length.or(current.max_length);
        let new_options = options.cloned().or_else(|| current.options.clone());
        let new_validation = validation.cloned().or_else(|| current.validation.clone());
        let new_component = component_type.or(current.component_type.as_deref());
        let new_status = status.unwrap_or(&current.status);

        let conn = pool.get().get().await?;
        let row = conn
            .query_one(
                "UPDATE sys_data_model_fields 
                 SET name = $1, label = $2, description = $3, default_value = $4, placeholder = $5,
                     sort_order = $6, required = $7, searchable = $8, sortable = $9,
                     list_show = $10, form_show = $11, read_only = $12,
                     min_length = $13, max_length = $14, options = $15, validation = $16,
                     component_type = $17, status = $18, updated_at = NOW()
                 WHERE id = $19 AND deleted_at IS NULL
                 RETURNING id, model_id, name, code, field_type, column_name, label, description,
                           default_value, placeholder, sort_order, required, unique_field,
                           searchable, sortable, list_show, form_show, read_only,
                           min_length, max_length, options, validation, component_type,
                           status, created_at, updated_at, deleted_at",
                &[
                    &new_name,
                    &new_label,
                    &new_desc,
                    &new_default,
                    &new_placeholder,
                    &new_sort,
                    &new_required,
                    &new_searchable,
                    &new_sortable,
                    &new_list_show,
                    &new_form_show,
                    &new_read_only,
                    &new_min_length,
                    &new_max_length,
                    &new_options,
                    &new_validation,
                    &new_component,
                    &new_status,
                    &field_id,
                ],
            )
            .await?;

        Ok(Some(DataModelField::from_row(&row)))
    }

    /// 根据 ID 查找字段
    pub async fn find_field_by_id(
        pool: &DbPool,
        field_id: Uuid,
    ) -> anyhow::Result<Option<DataModelField>> {
        let conn = pool.get().get().await?;
        let rows = conn
            .query(
                "SELECT id, model_id, name, code, field_type, column_name, label, description,
                        default_value, placeholder, sort_order, required, unique_field,
                        searchable, sortable, list_show, form_show, read_only,
                        min_length, max_length, options, validation, component_type,
                        status, created_at, updated_at, deleted_at
                 FROM sys_data_model_fields
                 WHERE id = $1 AND deleted_at IS NULL
                 LIMIT 1",
                &[&field_id],
            )
            .await?;

        if rows.is_empty() {
            Ok(None)
        } else {
            Ok(Some(DataModelField::from_row(&rows[0])))
        }
    }

    /// 删除字段（软删除）
    pub async fn delete_field(pool: &DbPool, field_id: Uuid) -> anyhow::Result<bool> {
        let conn = pool.get().get().await?;
        let result = conn
            .execute(
                "UPDATE sys_data_model_fields SET deleted_at = NOW(), updated_at = NOW()
                 WHERE id = $1 AND deleted_at IS NULL",
                &[&field_id],
            )
            .await?;

        Ok(result > 0)
    }
}
