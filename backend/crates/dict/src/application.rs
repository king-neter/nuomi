//! nbs-dict 应用服务层：负责字典类型与字典项的业务编排、唯一性约束、事务与审计日志。

use chrono::{DateTime, Utc};
use nbs_app_core::entities::{dict_items, dict_types};
use nbs_audit::application::AuditService;
use nbs_audit::infrastructure::NewAuditLog;
use nbs_common::AppError;
use sea_orm::{DatabaseConnection, Set, TransactionTrait};
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::domain::{validate_dict_code, validate_status, validate_tag_color};
use crate::infrastructure::DictRepository;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictTypeDto {
    pub id: Uuid,
    pub dict_code: String,
    pub dict_name: String,
    pub status: String,
    pub description: Option<String>,
    pub is_system: bool,
    pub item_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictTypeListResponse {
    pub items: Vec<DictTypeDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictItemDto {
    pub id: Uuid,
    pub dict_type_id: Uuid,
    pub item_label: String,
    pub item_value: String,
    pub sort_order: i32,
    pub tag_color: Option<String>,
    pub is_default: bool,
    pub status: String,
    pub remark: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictItemListResponse {
    pub items: Vec<DictItemDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DictDataResponse {
    pub dict_code: String,
    pub dict_name: String,
    pub items: Vec<DictItemDto>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDictTypeCmd {
    pub dict_code: String,
    pub dict_name: String,
    pub status: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDictTypeCmd {
    pub dict_name: Option<String>,
    pub status: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDictItemCmd {
    pub item_label: String,
    pub item_value: String,
    pub sort_order: Option<i32>,
    pub tag_color: Option<String>,
    pub is_default: Option<bool>,
    pub status: Option<String>,
    pub remark: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDictItemCmd {
    pub item_label: Option<String>,
    pub item_value: Option<String>,
    pub sort_order: Option<i32>,
    pub tag_color: Option<String>,
    pub is_default: Option<bool>,
    pub status: Option<String>,
    pub remark: Option<String>,
}

fn normalize_opt(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn to_type_dto(m: dict_types::Model, item_count: i64) -> DictTypeDto {
    DictTypeDto {
        id: m.id,
        dict_code: m.dict_code,
        dict_name: m.dict_name,
        status: m.status,
        description: m.description,
        is_system: m.is_system,
        item_count,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn to_item_dto(m: dict_items::Model) -> DictItemDto {
    DictItemDto {
        id: m.id,
        dict_type_id: m.dict_type_id,
        item_label: m.item_label,
        item_value: m.item_value,
        sort_order: m.sort_order,
        tag_color: m.tag_color,
        is_default: m.is_default,
        status: m.status,
        remark: m.remark,
        created_at: m.created_at,
        updated_at: m.updated_at,
    }
}

fn bad_request(code: &str, message: impl Into<String>, request_id: Option<String>) -> AppError {
    AppError::BadRequest {
        code: code.to_owned(),
        message: message.into(),
        request_id,
    }
}

pub struct DictService;

impl DictService {
    pub async fn list_types(
        db: &DatabaseConnection,
        keyword: Option<&str>,
        status: Option<&str>,
        rid: Option<String>,
    ) -> Result<DictTypeListResponse, AppError> {
        let rows = DictRepository::list_types(db, keyword, status)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
        let counts = DictRepository::count_items_by_type(db, &ids)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        let items = rows
            .into_iter()
            .map(|r| {
                let c = counts.get(&r.id).copied().unwrap_or(0);
                to_type_dto(r, c)
            })
            .collect();
        Ok(DictTypeListResponse { items })
    }

    pub async fn create_type(
        db: &DatabaseConnection,
        actor_id: Uuid,
        cmd: CreateDictTypeCmd,
        rid: Option<String>,
    ) -> Result<DictTypeDto, AppError> {
        let dict_code = validate_dict_code(&cmd.dict_code)
            .map_err(|msg| bad_request("INVALID_DICT_CODE", msg, rid.clone()))?;
        let dict_name = cmd.dict_name.trim().to_owned();
        if dict_name.is_empty() || dict_name.len() > 100 {
            return Err(bad_request(
                "INVALID_DICT_NAME",
                "字典名称不能为空且不超过 100 个字符",
                rid,
            ));
        }
        let status = validate_status(cmd.status.as_deref())
            .map_err(|msg| bad_request("INVALID_STATUS", msg, rid.clone()))?;

        if DictRepository::find_type_by_code(db, &dict_code)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .is_some()
        {
            return Err(AppError::Conflict {
                code: "DICT_CODE_EXISTS".to_owned(),
                message: format!("字典编码 '{dict_code}' 已存在"),
                request_id: rid,
            });
        }

        let now = Utc::now();
        let id = Uuid::new_v4();
        let model = dict_types::ActiveModel {
            id: Set(id),
            dict_code: Set(dict_code.clone()),
            dict_name: Set(dict_name.clone()),
            status: Set(status.to_owned()),
            description: Set(normalize_opt(cmd.description.as_deref())),
            is_system: Set(false),
            created_at: Set(now),
            updated_at: Set(now),
        };
        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        let inserted = DictRepository::insert_type(&txn, model)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DICT_TYPE_CREATE",
                resource_type: "dict_types",
                resource_id: Some(&id.to_string()),
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(json!({ "dictCode": dict_code, "dictName": dict_name })),
            },
        )
        .await;
        txn.commit()
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(to_type_dto(inserted, 0))
    }

    pub async fn update_type(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        cmd: UpdateDictTypeCmd,
        rid: Option<String>,
    ) -> Result<DictTypeDto, AppError> {
        let existing = DictRepository::find_type_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "字典类型不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let dict_name = match cmd.dict_name {
            Some(v) => {
                let t = v.trim().to_owned();
                if t.is_empty() || t.len() > 100 {
                    return Err(bad_request(
                        "INVALID_DICT_NAME",
                        "字典名称不能为空且不超过 100 个字符",
                        rid,
                    ));
                }
                t
            }
            None => existing.dict_name.clone(),
        };
        let status = match cmd.status {
            Some(s) => validate_status(Some(&s))
                .map_err(|msg| bad_request("INVALID_STATUS", msg, rid.clone()))?
                .to_owned(),
            None => existing.status.clone(),
        };
        let description = match cmd.description {
            Some(d) => normalize_opt(Some(&d)),
            None => existing.description.clone(),
        };

        let before = json!({
            "dictName": existing.dict_name,
            "status": existing.status,
            "description": existing.description,
        });
        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        let mut active: dict_types::ActiveModel = existing.into();
        active.dict_name = Set(dict_name.clone());
        active.status = Set(status.clone());
        active.description = Set(description.clone());
        active.updated_at = Set(Utc::now());
        let updated = DictRepository::update_type(&txn, active)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let counts = DictRepository::count_items_by_type(&txn, &[id])
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DICT_TYPE_UPDATE",
                resource_type: "dict_types",
                resource_id: Some(&id.to_string()),
                request_id: rid.as_deref(),
                before_data: Some(before),
                after_data: Some(json!({
                    "dictName": dict_name,
                    "status": status,
                    "description": description,
                })),
            },
        )
        .await;
        txn.commit()
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(to_type_dto(updated, counts.get(&id).copied().unwrap_or(0)))
    }

    pub async fn delete_type(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        rid: Option<String>,
    ) -> Result<(), AppError> {
        let existing = DictRepository::find_type_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "字典类型不存在".to_owned(),
                request_id: rid.clone(),
            })?;
        if existing.is_system {
            return Err(AppError::Conflict {
                code: "SYSTEM_DICT_PROTECTED".to_owned(),
                message: "系统内置字典禁止删除".to_owned(),
                request_id: rid,
            });
        }

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        DictRepository::delete_type(&txn, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DICT_TYPE_DELETE",
                resource_type: "dict_types",
                resource_id: Some(&id.to_string()),
                request_id: rid.as_deref(),
                before_data: Some(json!({
                    "dictCode": existing.dict_code,
                    "dictName": existing.dict_name,
                })),
                after_data: None,
            },
        )
        .await;
        txn.commit()
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(())
    }

    pub async fn list_items(
        db: &DatabaseConnection,
        dict_type_id: Uuid,
        rid: Option<String>,
    ) -> Result<DictItemListResponse, AppError> {
        DictRepository::find_type_by_id(db, dict_type_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "字典类型不存在".to_owned(),
                request_id: rid.clone(),
            })?;
        let items = DictRepository::list_items(db, dict_type_id, false)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?
            .into_iter()
            .map(to_item_dto)
            .collect();
        Ok(DictItemListResponse { items })
    }

    /// 按字典编码查询启用中的字典项（供 PC 端与小程序下拉框/标签展示使用）。
    pub async fn get_data_by_code(
        db: &DatabaseConnection,
        dict_code: &str,
        rid: Option<String>,
    ) -> Result<DictDataResponse, AppError> {
        let code = dict_code.trim();
        let dt = DictRepository::find_type_by_code(db, code)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: format!("未找到字典 '{code}'"),
                request_id: rid.clone(),
            })?;
        if dt.status != "ACTIVE" {
            return Ok(DictDataResponse {
                dict_code: dt.dict_code,
                dict_name: dt.dict_name,
                items: Vec::new(),
            });
        }
        let items = DictRepository::list_items(db, dt.id, true)
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?
            .into_iter()
            .map(to_item_dto)
            .collect();
        Ok(DictDataResponse {
            dict_code: dt.dict_code,
            dict_name: dt.dict_name,
            items,
        })
    }

    pub async fn create_item(
        db: &DatabaseConnection,
        actor_id: Uuid,
        dict_type_id: Uuid,
        cmd: CreateDictItemCmd,
        rid: Option<String>,
    ) -> Result<DictItemDto, AppError> {
        DictRepository::find_type_by_id(db, dict_type_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "字典类型不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let item_label = cmd.item_label.trim().to_owned();
        if item_label.is_empty() || item_label.len() > 100 {
            return Err(bad_request(
                "INVALID_DICT_LABEL",
                "字典标签不能为空且不超过 100 个字符",
                rid,
            ));
        }
        let item_value = cmd.item_value.trim().to_owned();
        if item_value.is_empty() || item_value.len() > 64 {
            return Err(bad_request(
                "INVALID_DICT_VALUE",
                "字典键值不能为空且不超过 64 个字符",
                rid,
            ));
        }
        let status = validate_status(cmd.status.as_deref())
            .map_err(|msg| bad_request("INVALID_STATUS", msg, rid.clone()))?;
        let tag_color = validate_tag_color(cmd.tag_color.as_deref())
            .map_err(|msg| bad_request("INVALID_TAG_COLOR", msg, rid.clone()))?;

        if DictRepository::find_item_by_type_and_value(db, dict_type_id, &item_value)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .is_some()
        {
            return Err(AppError::Conflict {
                code: "DICT_VALUE_EXISTS".to_owned(),
                message: format!("该字典下已存在键值 '{item_value}'"),
                request_id: rid,
            });
        }

        let is_default = cmd.is_default.unwrap_or(false);
        let sort_order = cmd.sort_order.unwrap_or(0);
        let id = Uuid::new_v4();
        let now = Utc::now();

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        if is_default {
            DictRepository::clear_other_defaults(&txn, dict_type_id, None)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
        }
        let inserted = DictRepository::insert_item(
            &txn,
            dict_items::ActiveModel {
                id: Set(id),
                dict_type_id: Set(dict_type_id),
                item_label: Set(item_label.clone()),
                item_value: Set(item_value.clone()),
                sort_order: Set(sort_order),
                tag_color: Set(tag_color),
                is_default: Set(is_default),
                status: Set(status.to_owned()),
                remark: Set(normalize_opt(cmd.remark.as_deref())),
                created_at: Set(now),
                updated_at: Set(now),
            },
        )
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DICT_ITEM_CREATE",
                resource_type: "dict_items",
                resource_id: Some(&id.to_string()),
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(json!({
                    "dictTypeId": dict_type_id,
                    "itemLabel": item_label,
                    "itemValue": item_value,
                })),
            },
        )
        .await;
        txn.commit()
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(to_item_dto(inserted))
    }

    pub async fn update_item(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        cmd: UpdateDictItemCmd,
        rid: Option<String>,
    ) -> Result<DictItemDto, AppError> {
        let existing = DictRepository::find_item_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "字典项不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let dict_type_id = existing.dict_type_id;
        let item_label = match cmd.item_label {
            Some(v) => {
                let t = v.trim().to_owned();
                if t.is_empty() || t.len() > 100 {
                    return Err(bad_request(
                        "INVALID_DICT_LABEL",
                        "字典标签不能为空且不超过 100 个字符",
                        rid,
                    ));
                }
                t
            }
            None => existing.item_label.clone(),
        };
        let item_value = match cmd.item_value {
            Some(v) => {
                let t = v.trim().to_owned();
                if t.is_empty() || t.len() > 64 {
                    return Err(bad_request(
                        "INVALID_DICT_VALUE",
                        "字典键值不能为空且不超过 64 个字符",
                        rid,
                    ));
                }
                t
            }
            None => existing.item_value.clone(),
        };
        if item_value != existing.item_value
            && DictRepository::find_item_by_type_and_value(db, dict_type_id, &item_value)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?
                .is_some()
        {
            return Err(AppError::Conflict {
                code: "DICT_VALUE_EXISTS".to_owned(),
                message: format!("该字典下已存在键值 '{item_value}'"),
                request_id: rid,
            });
        }
        let status = match cmd.status {
            Some(s) => validate_status(Some(&s))
                .map_err(|msg| bad_request("INVALID_STATUS", msg, rid.clone()))?
                .to_owned(),
            None => existing.status.clone(),
        };
        let tag_color = match cmd.tag_color {
            Some(c) => validate_tag_color(Some(&c))
                .map_err(|msg| bad_request("INVALID_TAG_COLOR", msg, rid.clone()))?,
            None => existing.tag_color.clone(),
        };
        let sort_order = cmd.sort_order.unwrap_or(existing.sort_order);
        let is_default = cmd.is_default.unwrap_or(existing.is_default);
        let remark = match cmd.remark {
            Some(r) => normalize_opt(Some(&r)),
            None => existing.remark.clone(),
        };

        let before = json!({
            "itemLabel": existing.item_label,
            "itemValue": existing.item_value,
            "status": existing.status,
            "isDefault": existing.is_default,
        });
        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        if is_default {
            DictRepository::clear_other_defaults(&txn, dict_type_id, Some(id))
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
        }
        let mut active: dict_items::ActiveModel = existing.into();
        active.item_label = Set(item_label.clone());
        active.item_value = Set(item_value.clone());
        active.sort_order = Set(sort_order);
        active.tag_color = Set(tag_color);
        active.is_default = Set(is_default);
        active.status = Set(status.clone());
        active.remark = Set(remark);
        active.updated_at = Set(Utc::now());
        let updated = DictRepository::update_item(&txn, active)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DICT_ITEM_UPDATE",
                resource_type: "dict_items",
                resource_id: Some(&id.to_string()),
                request_id: rid.as_deref(),
                before_data: Some(before),
                after_data: Some(json!({
                    "itemLabel": item_label,
                    "itemValue": item_value,
                    "status": status,
                    "isDefault": is_default,
                })),
            },
        )
        .await;
        txn.commit()
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(to_item_dto(updated))
    }

    pub async fn delete_item(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        rid: Option<String>,
    ) -> Result<(), AppError> {
        let existing = DictRepository::find_item_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "字典项不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;
        DictRepository::delete_item(&txn, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "DICT_ITEM_DELETE",
                resource_type: "dict_items",
                resource_id: Some(&id.to_string()),
                request_id: rid.as_deref(),
                before_data: Some(json!({
                    "dictTypeId": existing.dict_type_id,
                    "itemLabel": existing.item_label,
                    "itemValue": existing.item_value,
                })),
                after_data: None,
            },
        )
        .await;
        txn.commit()
            .await
            .map_err(|_| AppError::Internal { request_id: rid })?;
        Ok(())
    }
}
