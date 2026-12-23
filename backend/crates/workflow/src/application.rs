//! 审批流应用服务层：流程定义版本化、实例发起、多节点或签/会签流转与业务状态同步。

use app_core::entities::{
    daily_report_reviews, workflow_definitions, workflow_instances, workflow_nodes, workflow_tasks,
};
use audit::application::AuditService;
use audit::infrastructure::NewAuditLog;
use chrono::{DateTime, Utc};
use common::AppError;
use sea_orm::{ConnectionTrait, DatabaseConnection, Set, TransactionTrait};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;

use crate::infrastructure::WorkflowRepository;

const SUPER_ADMIN_ROLE: &str = "SUPER_ADMIN";

pub const BIZ_TYPE_BUSINESS_DAILY: &str = "BUSINESS_DAILY";
pub const BIZ_TYPE_REPORT_ADJUSTMENT: &str = "REPORT_ADJUSTMENT";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowNodeInput {
    pub node_name: String,
    pub approver_type: String,
    pub approver_ref: String,
    #[serde(default = "default_approval_mode")]
    pub approval_mode: String,
    #[serde(default = "default_scope_mode")]
    pub scope_mode: String,
}

fn default_approval_mode() -> String {
    "ANY".to_owned()
}

fn default_scope_mode() -> String {
    "STORE".to_owned()
}

fn default_status_active() -> String {
    "ACTIVE".to_owned()
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateWorkflowDefinitionCmd {
    pub flow_code: String,
    pub flow_name: String,
    pub biz_type: String,
    #[serde(default = "default_status_active")]
    pub status: String,
    pub description: Option<String>,
    pub nodes: Vec<WorkflowNodeInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateWorkflowDefinitionCmd {
    pub flow_name: String,
    #[serde(default = "default_status_active")]
    pub status: String,
    pub description: Option<String>,
    pub nodes: Vec<WorkflowNodeInput>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowNodeDto {
    pub id: Uuid,
    pub definition_id: Uuid,
    pub node_order: i32,
    pub node_name: String,
    pub approver_type: String,
    pub approver_ref: String,
    pub approval_mode: String,
    pub scope_mode: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowDefinitionDto {
    pub id: Uuid,
    pub flow_code: String,
    pub flow_name: String,
    pub biz_type: String,
    pub version: i32,
    pub status: String,
    pub description: Option<String>,
    pub nodes: Vec<WorkflowNodeDto>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowDefinitionListResponse {
    pub items: Vec<WorkflowDefinitionDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowTaskDto {
    pub id: Uuid,
    pub instance_id: Uuid,
    pub flow_code: Option<String>,
    pub flow_name: Option<String>,
    pub definition_version: Option<i32>,
    pub biz_type: String,
    pub biz_id: Uuid,
    pub biz_date: Option<String>,
    pub store_id: Option<Uuid>,
    pub store_name: Option<String>,
    pub submitted_by: Option<Uuid>,
    pub submitted_by_name: Option<String>,
    pub node_order: i32,
    pub node_name: String,
    pub approver_type: String,
    pub approver_ref: String,
    pub scope_mode: String,
    pub assignee_user_id: Option<Uuid>,
    pub assignee_name: Option<String>,
    pub instance_status: String,
    pub status: String,
    pub comment: Option<String>,
    pub can_handle: bool,
    pub created_at: DateTime<Utc>,
    pub handled_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowTaskListResponse {
    pub items: Vec<WorkflowTaskDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowInstanceDto {
    pub id: Uuid,
    pub definition_id: Uuid,
    pub flow_code: Option<String>,
    pub flow_name: Option<String>,
    pub definition_version: i32,
    pub biz_type: String,
    pub biz_id: Uuid,
    pub store_id: Option<Uuid>,
    pub submitted_by: Option<Uuid>,
    pub submitted_by_name: Option<String>,
    pub current_node_order: i32,
    pub status: String,
    pub version: i32,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub tasks: Vec<WorkflowTaskDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkflowInstanceListResponse {
    pub items: Vec<WorkflowInstanceDto>,
}

#[derive(Debug, Clone)]
pub struct AdvanceTaskOutcome {
    pub task_id: Uuid,
    pub instance_id: Uuid,
    pub instance_status: String,
    pub node_completed: bool,
    pub current_node_order: i32,
    pub next_node_name: Option<String>,
}

fn bad_req(code: &str, message: impl Into<String>, rid: Option<String>) -> AppError {
    AppError::BadRequest {
        code: code.to_owned(),
        message: message.into(),
        request_id: rid,
    }
}

fn normalize_opt(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn validate_biz_type(raw: &str, rid: Option<String>) -> Result<String, AppError> {
    let up = raw.trim().to_ascii_uppercase();
    if matches!(
        up.as_str(),
        BIZ_TYPE_BUSINESS_DAILY | BIZ_TYPE_REPORT_ADJUSTMENT
    ) {
        Ok(up)
    } else {
        Err(bad_req(
            "WORKFLOW_INVALID_BIZ_TYPE",
            format!("不支持的业务类型: {raw}"),
            rid,
        ))
    }
}

fn validate_def_status(raw: &str, rid: Option<String>) -> Result<String, AppError> {
    let up = raw.trim().to_ascii_uppercase();
    if matches!(up.as_str(), "ACTIVE" | "DISABLED") {
        Ok(up)
    } else {
        Err(bad_req(
            "WORKFLOW_INVALID_STATUS",
            format!("非法流程状态: {raw}"),
            rid,
        ))
    }
}

fn validate_flow_code(raw: &str, rid: Option<String>) -> Result<String, AppError> {
    let trimmed = raw.trim();
    if trimmed.is_empty()
        || trimmed.len() > 64
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(bad_req(
            "WORKFLOW_INVALID_CODE",
            "流程编码须为 1-64 位字母、数字、下划线或短横线",
            rid,
        ));
    }
    Ok(trimmed.to_owned())
}

fn validate_nodes(
    nodes: &[WorkflowNodeInput],
    rid: Option<String>,
) -> Result<Vec<WorkflowNodeInput>, AppError> {
    if nodes.is_empty() {
        return Err(bad_req(
            "WORKFLOW_EMPTY_NODES",
            "审批流至少需要配置 1 个审批节点",
            rid,
        ));
    }
    let mut normalized = Vec::with_capacity(nodes.len());
    for (idx, node) in nodes.iter().enumerate() {
        let name = node.node_name.trim();
        if name.is_empty() || name.len() > 100 {
            return Err(bad_req(
                "WORKFLOW_INVALID_NODE",
                format!("第 {} 个节点名称不能为空且不超过 100 字符", idx + 1),
                rid,
            ));
        }
        let approver_type = node.approver_type.trim().to_ascii_uppercase();
        if !matches!(approver_type.as_str(), "ROLE" | "USER") {
            return Err(bad_req(
                "WORKFLOW_INVALID_NODE",
                format!("第 {} 个节点审批人类型仅支持 ROLE 或 USER", idx + 1),
                rid,
            ));
        }
        let approver_ref = node.approver_ref.trim();
        if approver_ref.is_empty() || approver_ref.len() > 64 {
            return Err(bad_req(
                "WORKFLOW_INVALID_NODE",
                format!("第 {} 个节点审批对象不能为空", idx + 1),
                rid,
            ));
        }
        if approver_type == "USER" && Uuid::parse_str(approver_ref).is_err() {
            return Err(bad_req(
                "WORKFLOW_INVALID_NODE",
                format!("第 {} 个节点指定用户 ID 格式无效", idx + 1),
                rid,
            ));
        }
        let approval_mode = node.approval_mode.trim().to_ascii_uppercase();
        if !matches!(approval_mode.as_str(), "ANY" | "ALL") {
            return Err(bad_req(
                "WORKFLOW_INVALID_NODE",
                format!(
                    "第 {} 个节点审批模式仅支持 ANY（或签）或 ALL（会签）",
                    idx + 1
                ),
                rid,
            ));
        }
        let scope_mode = node.scope_mode.trim().to_ascii_uppercase();
        if !matches!(scope_mode.as_str(), "STORE" | "ALL") {
            return Err(bad_req(
                "WORKFLOW_INVALID_NODE",
                format!("第 {} 个节点范围模式仅支持 STORE 或 ALL", idx + 1),
                rid,
            ));
        }
        normalized.push(WorkflowNodeInput {
            node_name: name.to_owned(),
            approver_type,
            approver_ref: approver_ref.to_owned(),
            approval_mode,
            scope_mode,
        });
    }
    Ok(normalized)
}

fn node_to_dto(m: workflow_nodes::Model) -> WorkflowNodeDto {
    WorkflowNodeDto {
        id: m.id,
        definition_id: m.definition_id,
        node_order: m.node_order,
        node_name: m.node_name,
        approver_type: m.approver_type,
        approver_ref: m.approver_ref,
        approval_mode: m.approval_mode,
        scope_mode: m.scope_mode,
    }
}

fn is_actor_matched(task: &workflow_tasks::Model, actor_id: Uuid, role_codes: &[String]) -> bool {
    if task.approver_type == "USER" {
        return task.approver_ref == actor_id.to_string();
    }
    if task.approver_type == "ROLE" {
        return task
            .approver_ref
            .split(',')
            .map(str::trim)
            .any(|target| !target.is_empty() && role_codes.iter().any(|r| r == target));
    }
    false
}

async fn create_node_tasks_in_txn<C: ConnectionTrait>(
    txn: &C,
    instance_id: Uuid,
    node: &workflow_nodes::Model,
) -> Result<(), AppError> {
    let now = Utc::now();
    if node.approver_type == "ROLE" && node.approval_mode == "ALL" {
        let mut user_id_set = BTreeSet::new();
        for rc in node
            .approver_ref
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let ids = WorkflowRepository::find_active_user_ids_by_role_code(txn, rc)
                .await
                .map_err(|_| AppError::Internal { request_id: None })?;
            user_id_set.extend(ids);
        }
        let user_ids: Vec<Uuid> = user_id_set.into_iter().collect();
        if !user_ids.is_empty() {
            for uid in user_ids {
                let task = workflow_tasks::ActiveModel {
                    id: Set(Uuid::new_v4()),
                    instance_id: Set(instance_id),
                    node_id: Set(node.id),
                    node_order: Set(node.node_order),
                    node_name_snapshot: Set(node.node_name.clone()),
                    approver_type: Set("USER".to_owned()),
                    approver_ref: Set(uid.to_string()),
                    scope_mode: Set(node.scope_mode.clone()),
                    assignee_user_id: Set(None),
                    status: Set("PENDING".to_owned()),
                    comment: Set(None),
                    created_at: Set(now),
                    handled_at: Set(None),
                };
                WorkflowRepository::insert_task(txn, task)
                    .await
                    .map_err(|_| AppError::Internal { request_id: None })?;
            }
            return Ok(());
        }
    }

    let task = workflow_tasks::ActiveModel {
        id: Set(Uuid::new_v4()),
        instance_id: Set(instance_id),
        node_id: Set(node.id),
        node_order: Set(node.node_order),
        node_name_snapshot: Set(node.node_name.clone()),
        approver_type: Set(node.approver_type.clone()),
        approver_ref: Set(node.approver_ref.clone()),
        scope_mode: Set(node.scope_mode.clone()),
        assignee_user_id: Set(None),
        status: Set("PENDING".to_owned()),
        comment: Set(None),
        created_at: Set(now),
        handled_at: Set(None),
    };
    WorkflowRepository::insert_task(txn, task)
        .await
        .map_err(|_| AppError::Internal { request_id: None })?;
    Ok(())
}

pub struct WorkflowService;

impl WorkflowService {
    pub async fn list_definitions(
        db: &DatabaseConnection,
        biz_type: Option<&str>,
        status: Option<&str>,
        rid: Option<String>,
    ) -> Result<WorkflowDefinitionListResponse, AppError> {
        let defs = WorkflowRepository::list_definitions(db, biz_type, status)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let def_ids: Vec<Uuid> = defs.iter().map(|d| d.id).collect();
        let all_nodes = WorkflowRepository::list_nodes_by_definitions(db, &def_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let mut node_map: HashMap<Uuid, Vec<WorkflowNodeDto>> = HashMap::new();
        for n in all_nodes {
            node_map
                .entry(n.definition_id)
                .or_default()
                .push(node_to_dto(n));
        }
        let items = defs
            .into_iter()
            .map(|d| WorkflowDefinitionDto {
                nodes: node_map.remove(&d.id).unwrap_or_default(),
                id: d.id,
                flow_code: d.flow_code,
                flow_name: d.flow_name,
                biz_type: d.biz_type,
                version: d.version,
                status: d.status,
                description: d.description,
                created_at: d.created_at,
                updated_at: d.updated_at,
            })
            .collect();
        Ok(WorkflowDefinitionListResponse { items })
    }

    pub async fn create_definition(
        db: &DatabaseConnection,
        actor_id: Uuid,
        cmd: CreateWorkflowDefinitionCmd,
        rid: Option<String>,
    ) -> Result<WorkflowDefinitionDto, AppError> {
        let flow_code = validate_flow_code(&cmd.flow_code, rid.clone())?;
        let flow_name = cmd.flow_name.trim().to_owned();
        if flow_name.is_empty() || flow_name.len() > 100 {
            return Err(bad_req(
                "WORKFLOW_INVALID_NAME",
                "流程名称不能为空且不超过 100 字符",
                rid,
            ));
        }
        let biz_type = validate_biz_type(&cmd.biz_type, rid.clone())?;
        let status = validate_def_status(&cmd.status, rid.clone())?;
        let nodes = validate_nodes(&cmd.nodes, rid.clone())?;

        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let max_ver = WorkflowRepository::find_max_version_by_flow_code(&txn, &flow_code)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let next_ver = max_ver + 1;

        if status == "ACTIVE" {
            WorkflowRepository::disable_active_by_flow_code(&txn, &flow_code)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
        }

        let now = Utc::now();
        let def_id = Uuid::new_v4();
        let def_model = WorkflowRepository::insert_definition(
            &txn,
            workflow_definitions::ActiveModel {
                id: Set(def_id),
                flow_code: Set(flow_code.clone()),
                flow_name: Set(flow_name.clone()),
                biz_type: Set(biz_type.clone()),
                version: Set(next_ver),
                status: Set(status.clone()),
                description: Set(normalize_opt(cmd.description.as_deref())),
                created_at: Set(now),
                updated_at: Set(now),
            },
        )
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let mut node_dtos = Vec::with_capacity(nodes.len());
        for (idx, n) in nodes.into_iter().enumerate() {
            let node_model = WorkflowRepository::insert_node(
                &txn,
                workflow_nodes::ActiveModel {
                    id: Set(Uuid::new_v4()),
                    definition_id: Set(def_id),
                    node_order: Set((idx + 1) as i32),
                    node_name: Set(n.node_name),
                    approver_type: Set(n.approver_type),
                    approver_ref: Set(n.approver_ref),
                    approval_mode: Set(n.approval_mode),
                    scope_mode: Set(n.scope_mode),
                    created_at: Set(now),
                    updated_at: Set(now),
                },
            )
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
            node_dtos.push(node_to_dto(node_model));
        }

        let def_id_str = def_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: "WORKFLOW_DEFINITION_CREATE",
                resource_type: "workflow_definition",
                resource_id: Some(&def_id_str),
                request_id: rid.as_deref(),
                before_data: None,
                after_data: Some(json!({
                    "flow_code": flow_code,
                    "version": next_ver,
                    "status": status,
                    "node_count": node_dtos.len(),
                })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Ok(WorkflowDefinitionDto {
            id: def_model.id,
            flow_code: def_model.flow_code,
            flow_name: def_model.flow_name,
            biz_type: def_model.biz_type,
            version: def_model.version,
            status: def_model.status,
            description: def_model.description,
            nodes: node_dtos,
            created_at: def_model.created_at,
            updated_at: def_model.updated_at,
        })
    }

    /// 更新流程配置会自动发布新版本，避免影响在途流程实例。
    pub async fn update_definition(
        db: &DatabaseConnection,
        actor_id: Uuid,
        id: Uuid,
        cmd: UpdateWorkflowDefinitionCmd,
        rid: Option<String>,
    ) -> Result<WorkflowDefinitionDto, AppError> {
        let existing = WorkflowRepository::find_definition_by_id(db, id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "流程定义不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        Self::create_definition(
            db,
            actor_id,
            CreateWorkflowDefinitionCmd {
                flow_code: existing.flow_code,
                flow_name: cmd.flow_name,
                biz_type: existing.biz_type,
                status: cmd.status,
                description: cmd.description,
                nodes: cmd.nodes,
            },
            rid,
        )
        .await
    }

    /// 在业务提交事务内启动最新启用的审批流实例（若无启用定义则返回 `Ok(None)`）。
    pub async fn start_instance_in_txn<C: ConnectionTrait>(
        txn: &C,
        biz_type: &str,
        biz_id: Uuid,
        store_id: Option<Uuid>,
        submitted_by: Uuid,
        rid: Option<String>,
    ) -> Result<Option<Uuid>, AppError> {
        let Some(def) = WorkflowRepository::find_active_definition_by_biz_type(txn, biz_type)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
        else {
            return Ok(None);
        };

        let nodes = WorkflowRepository::list_nodes_by_definition(txn, def.id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let Some(first_node) = nodes.first() else {
            return Ok(None);
        };

        if let Some(old_running) = WorkflowRepository::find_running_instance(txn, biz_type, biz_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
        {
            WorkflowRepository::cancel_pending_tasks_by_instance(
                txn,
                old_running.id,
                None,
                Some("重新提交自动取消旧待办"),
            )
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
            let mut active: workflow_instances::ActiveModel = old_running.into();
            active.status = Set("WITHDRAWN".to_owned());
            active.finished_at = Set(Some(Utc::now()));
            active.updated_at = Set(Utc::now());
            WorkflowRepository::update_instance(txn, active)
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
        }

        let now = Utc::now();
        let inst_id = Uuid::new_v4();
        WorkflowRepository::insert_instance(
            txn,
            workflow_instances::ActiveModel {
                id: Set(inst_id),
                definition_id: Set(def.id),
                definition_version: Set(def.version),
                biz_type: Set(biz_type.to_owned()),
                biz_id: Set(biz_id),
                store_id: Set(store_id),
                submitted_by: Set(Some(submitted_by)),
                current_node_order: Set(first_node.node_order),
                status: Set("RUNNING".to_owned()),
                version: Set(1),
                started_at: Set(now),
                finished_at: Set(None),
                updated_at: Set(now),
            },
        )
        .await
        .map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        create_node_tasks_in_txn(txn, inst_id, first_node).await?;
        Ok(Some(inst_id))
    }

    /// 在撤回事务内终止运行中的审批流实例并取消所有待办任务。
    pub async fn withdraw_instance_in_txn<C: ConnectionTrait>(
        txn: &C,
        biz_type: &str,
        biz_id: Uuid,
        comment: Option<&str>,
        rid: Option<String>,
    ) -> Result<bool, AppError> {
        let Some(inst) = WorkflowRepository::find_running_instance(txn, biz_type, biz_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
        else {
            return Ok(false);
        };
        let inst_id = inst.id;
        WorkflowRepository::cancel_pending_tasks_by_instance(txn, inst_id, None, comment)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let mut active: workflow_instances::ActiveModel = inst.into();
        let next_ver = match active.version {
            Set(v) => v + 1,
            _ => 2,
        };
        active.status = Set("WITHDRAWN".to_owned());
        active.version = Set(next_ver);
        active.finished_at = Set(Some(Utc::now()));
        active.updated_at = Set(Utc::now());
        WorkflowRepository::update_instance(txn, active)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        Ok(true)
    }

    /// 从业务侧（如旧的 `/business/dailies/{id}/approve|reject`）推进运行中的审批实例。
    /// 若无运行中实例（如历史遗留数据），返回 `Ok(None)` 交由业务侧状态机兜底。
    #[allow(clippy::too_many_arguments)]
    pub async fn advance_running_instance_in_txn<C: ConnectionTrait>(
        txn: &C,
        biz_type: &str,
        biz_id: Uuid,
        actor_id: Uuid,
        role_codes: &[String],
        approve: bool,
        comment: Option<&str>,
        rid: Option<String>,
    ) -> Result<Option<AdvanceTaskOutcome>, AppError> {
        let Some(inst) = WorkflowRepository::find_running_instance(txn, biz_type, biz_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
        else {
            return Ok(None);
        };

        let tasks = WorkflowRepository::list_tasks_by_instance(txn, inst.id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let eligible = tasks
            .into_iter()
            .find(|t| t.status == "PENDING" && is_actor_matched(t, actor_id, role_codes))
            .ok_or_else(|| AppError::Forbidden {
                request_id: rid.clone(),
            })?;

        let outcome = Self::process_task_in_txn(
            txn, inst, eligible, actor_id, role_codes, approve, comment, rid,
        )
        .await?;
        Ok(Some(outcome))
    }

    #[allow(clippy::too_many_arguments)]
    async fn process_task_in_txn<C: ConnectionTrait>(
        txn: &C,
        inst: workflow_instances::Model,
        task: workflow_tasks::Model,
        actor_id: Uuid,
        role_codes: &[String],
        approve: bool,
        comment: Option<&str>,
        rid: Option<String>,
    ) -> Result<AdvanceTaskOutcome, AppError> {
        if inst.status != "RUNNING" || task.status != "PENDING" {
            return Err(AppError::Conflict {
                code: "WORKFLOW_TASK_ALREADY_HANDLED".to_owned(),
                message: "该审批任务已处理或流程已结束，请刷新后重试".to_owned(),
                request_id: rid,
            });
        }
        if inst.submitted_by == Some(actor_id) {
            return Err(AppError::Forbidden { request_id: rid });
        }
        if !is_actor_matched(&task, actor_id, role_codes) {
            return Err(AppError::Forbidden { request_id: rid });
        }
        let cleaned_comment = normalize_opt(comment);
        if !approve && cleaned_comment.is_none() {
            return Err(bad_req(
                "WORKFLOW_BAD_REQUEST",
                "驳回审批必须填写非空原因",
                rid,
            ));
        }

        let nodes = WorkflowRepository::list_nodes_by_definition(txn, inst.definition_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let current_node = nodes
            .iter()
            .find(|n| n.node_order == task.node_order)
            .ok_or_else(|| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let now = Utc::now();
        let inst_id = inst.id;
        let task_id = task.id;
        let current_node_order = task.node_order;
        let mut task_active: workflow_tasks::ActiveModel = task.into();
        task_active.status = Set(if approve {
            "APPROVED".to_owned()
        } else {
            "REJECTED".to_owned()
        });
        task_active.assignee_user_id = Set(Some(actor_id));
        task_active.comment = Set(cleaned_comment.clone());
        task_active.handled_at = Set(Some(now));
        WorkflowRepository::update_task(txn, task_active)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let (instance_status, node_completed, next_order, next_node_name) = if !approve {
            WorkflowRepository::cancel_pending_tasks_by_instance(
                txn,
                inst_id,
                Some(task_id),
                Some("前置审批驳回自动取消"),
            )
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
            ("REJECTED".to_owned(), true, current_node_order, None)
        } else {
            let still_waiting = if current_node.approval_mode == "ANY" {
                WorkflowRepository::cancel_pending_tasks_by_node(
                    txn,
                    inst_id,
                    current_node_order,
                    task_id,
                )
                .await
                .map_err(|_| AppError::Internal {
                    request_id: rid.clone(),
                })?;
                false
            } else {
                let all_tasks = WorkflowRepository::list_tasks_by_instance(txn, inst_id)
                    .await
                    .map_err(|_| AppError::Internal {
                        request_id: rid.clone(),
                    })?;
                all_tasks
                    .iter()
                    .any(|t| t.node_order == current_node_order && t.status == "PENDING")
            };

            if still_waiting {
                ("RUNNING".to_owned(), false, current_node_order, None)
            } else if let Some(next_node) = nodes.iter().find(|n| n.node_order > current_node_order)
            {
                create_node_tasks_in_txn(txn, inst_id, next_node).await?;
                (
                    "RUNNING".to_owned(),
                    true,
                    next_node.node_order,
                    Some(next_node.node_name.clone()),
                )
            } else {
                ("APPROVED".to_owned(), true, current_node_order, None)
            }
        };

        let mut inst_active: workflow_instances::ActiveModel = inst.into();
        let next_ver = match inst_active.version {
            Set(v) => v + 1,
            _ => 2,
        };
        inst_active.current_node_order = Set(next_order);
        inst_active.status = Set(instance_status.clone());
        inst_active.version = Set(next_ver);
        inst_active.updated_at = Set(now);
        if instance_status != "RUNNING" {
            inst_active.finished_at = Set(Some(now));
        }
        WorkflowRepository::update_instance(txn, inst_active)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        Ok(AdvanceTaskOutcome {
            task_id,
            instance_id: inst_id,
            instance_status,
            node_completed,
            current_node_order: next_order,
            next_node_name,
        })
    }

    /// 从管理后台“我的待办”直接处理审批任务，并在同一事务内同步营业日报状态与审核流水。
    pub async fn handle_task(
        db: &DatabaseConnection,
        actor_id: Uuid,
        role_codes: &[String],
        task_id: Uuid,
        approve: bool,
        comment: Option<&str>,
        rid: Option<String>,
    ) -> Result<WorkflowInstanceDto, AppError> {
        let txn = db.begin().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        let task = WorkflowRepository::find_task_by_id(&txn, task_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "审批任务不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let inst = WorkflowRepository::find_instance_by_id(&txn, task.instance_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "审批实例不存在".to_owned(),
                request_id: rid.clone(),
            })?;

        let biz_type = inst.biz_type.clone();
        let biz_id = inst.biz_id;
        let node_name = task.node_name_snapshot.clone();

        let outcome = Self::process_task_in_txn(
            &txn,
            inst,
            task,
            actor_id,
            role_codes,
            approve,
            comment,
            rid.clone(),
        )
        .await?;

        if biz_type == BIZ_TYPE_BUSINESS_DAILY
            && (outcome.instance_status == "APPROVED" || outcome.instance_status == "REJECTED")
        {
            let to_status = outcome.instance_status.as_str();
            let is_approved = to_status == "APPROVED";
            let affected = WorkflowRepository::update_daily_after_workflow(
                &txn,
                biz_id,
                to_status,
                actor_id,
                is_approved,
            )
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
            if affected == 0 {
                let _ = txn.rollback().await;
                return Err(AppError::Conflict {
                    code: "VERSION_CONFLICT".to_owned(),
                    message: "关联日报状态已变更，请刷新后重试".to_owned(),
                    request_id: rid,
                });
            }
            WorkflowRepository::insert_daily_review(
                &txn,
                daily_report_reviews::ActiveModel {
                    id: Set(Uuid::new_v4()),
                    daily_id: Set(biz_id),
                    action: Set(if is_approved {
                        "APPROVE".to_owned()
                    } else {
                        "REJECT".to_owned()
                    }),
                    reviewer_id: Set(Some(actor_id)),
                    review_comment: Set(
                        normalize_opt(comment).or_else(|| Some(format!("[{node_name}] 审批通过")))
                    ),
                    from_status: Set("PENDING_REVIEW".to_owned()),
                    to_status: Set(to_status.to_owned()),
                    created_at: Set(Utc::now()),
                },
            )
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        }

        let task_id_str = outcome.task_id.to_string();
        AuditService::record(
            &txn,
            NewAuditLog {
                actor_user_id: Some(actor_id),
                action: if approve {
                    "WORKFLOW_TASK_APPROVE"
                } else {
                    "WORKFLOW_TASK_REJECT"
                },
                resource_type: "workflow_task",
                resource_id: Some(&task_id_str),
                request_id: rid.as_deref(),
                before_data: Some(json!({ "biz_type": biz_type, "biz_id": biz_id })),
                after_data: Some(json!({
                    "instance_status": outcome.instance_status,
                    "node_completed": outcome.node_completed,
                    "next_node_name": outcome.next_node_name,
                    "comment": comment,
                })),
            },
        )
        .await;

        txn.commit().await.map_err(|_| AppError::Internal {
            request_id: rid.clone(),
        })?;

        Self::get_instance_dto(db, outcome.instance_id, actor_id, role_codes, rid).await
    }

    pub async fn list_pending_tasks(
        db: &DatabaseConnection,
        actor_id: Uuid,
        role_codes: &[String],
        rid: Option<String>,
    ) -> Result<WorkflowTaskListResponse, AppError> {
        let raw_tasks = WorkflowRepository::list_pending_tasks(db)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let is_super = role_codes.iter().any(|r| r == SUPER_ADMIN_ROLE);
        let filtered: Vec<workflow_tasks::Model> = raw_tasks
            .into_iter()
            .filter(|t| is_super || is_actor_matched(t, actor_id, role_codes))
            .collect();
        let items = Self::hydrate_tasks(db, filtered, actor_id, role_codes, true, rid).await?;
        Ok(WorkflowTaskListResponse { items })
    }

    pub async fn list_done_tasks(
        db: &DatabaseConnection,
        actor_id: Uuid,
        role_codes: &[String],
        scope: Option<&str>,
        rid: Option<String>,
    ) -> Result<WorkflowTaskListResponse, AppError> {
        let is_super = role_codes.iter().any(|r| r == SUPER_ADMIN_ROLE);
        let filter_user = if is_super && scope == Some("all") {
            None
        } else {
            Some(actor_id)
        };
        let raw_tasks = WorkflowRepository::list_done_tasks(db, filter_user)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let items = Self::hydrate_tasks(db, raw_tasks, actor_id, role_codes, false, rid).await?;
        Ok(WorkflowTaskListResponse { items })
    }

    pub async fn list_instances_by_biz(
        db: &DatabaseConnection,
        biz_type: &str,
        biz_id: Uuid,
        actor_id: Uuid,
        role_codes: &[String],
        rid: Option<String>,
    ) -> Result<WorkflowInstanceListResponse, AppError> {
        let bt = validate_biz_type(biz_type, rid.clone())?;
        let insts = WorkflowRepository::list_instances_by_biz(db, &bt, biz_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let inst_ids: Vec<Uuid> = insts.iter().map(|i| i.id).collect();
        let def_ids: Vec<Uuid> = insts.iter().map(|i| i.definition_id).collect();
        let user_ids: Vec<Uuid> = insts.iter().filter_map(|i| i.submitted_by).collect();

        let defs = WorkflowRepository::find_definitions_by_ids(db, &def_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let def_map: HashMap<Uuid, workflow_definitions::Model> =
            defs.into_iter().map(|d| (d.id, d)).collect();

        let tasks = WorkflowRepository::list_tasks_by_instances(db, &inst_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let task_dtos =
            Self::hydrate_tasks(db, tasks, actor_id, role_codes, false, rid.clone()).await?;
        let mut task_map: HashMap<Uuid, Vec<WorkflowTaskDto>> = HashMap::new();
        for t in task_dtos {
            task_map.entry(t.instance_id).or_default().push(t);
        }

        let user_names = WorkflowRepository::find_user_display_names(db, &user_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let items = insts
            .into_iter()
            .map(|inst| {
                let def = def_map.get(&inst.definition_id);
                WorkflowInstanceDto {
                    id: inst.id,
                    definition_id: inst.definition_id,
                    flow_code: def.map(|d| d.flow_code.clone()),
                    flow_name: def.map(|d| d.flow_name.clone()),
                    definition_version: inst.definition_version,
                    biz_type: inst.biz_type,
                    biz_id: inst.biz_id,
                    store_id: inst.store_id,
                    submitted_by: inst.submitted_by,
                    submitted_by_name: inst.submitted_by.and_then(|u| user_names.get(&u).cloned()),
                    current_node_order: inst.current_node_order,
                    status: inst.status,
                    version: inst.version,
                    started_at: inst.started_at,
                    finished_at: inst.finished_at,
                    tasks: task_map.remove(&inst.id).unwrap_or_default(),
                }
            })
            .collect();

        Ok(WorkflowInstanceListResponse { items })
    }

    async fn get_instance_dto(
        db: &DatabaseConnection,
        instance_id: Uuid,
        actor_id: Uuid,
        role_codes: &[String],
        rid: Option<String>,
    ) -> Result<WorkflowInstanceDto, AppError> {
        let inst = WorkflowRepository::find_instance_by_id(db, instance_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?
            .ok_or_else(|| AppError::NotFound {
                message: "审批实例不存在".to_owned(),
                request_id: rid.clone(),
            })?;
        let def = WorkflowRepository::find_definition_by_id(db, inst.definition_id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let tasks = WorkflowRepository::list_tasks_by_instance(db, inst.id)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let task_dtos =
            Self::hydrate_tasks(db, tasks, actor_id, role_codes, false, rid.clone()).await?;
        let mut user_ids = Vec::new();
        if let Some(u) = inst.submitted_by {
            user_ids.push(u);
        }
        let user_names = WorkflowRepository::find_user_display_names(db, &user_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        Ok(WorkflowInstanceDto {
            id: inst.id,
            definition_id: inst.definition_id,
            flow_code: def.as_ref().map(|d| d.flow_code.clone()),
            flow_name: def.as_ref().map(|d| d.flow_name.clone()),
            definition_version: inst.definition_version,
            biz_type: inst.biz_type,
            biz_id: inst.biz_id,
            store_id: inst.store_id,
            submitted_by: inst.submitted_by,
            submitted_by_name: inst.submitted_by.and_then(|u| user_names.get(&u).cloned()),
            current_node_order: inst.current_node_order,
            status: inst.status,
            version: inst.version,
            started_at: inst.started_at,
            finished_at: inst.finished_at,
            tasks: task_dtos,
        })
    }

    async fn hydrate_tasks(
        db: &DatabaseConnection,
        tasks: Vec<workflow_tasks::Model>,
        actor_id: Uuid,
        role_codes: &[String],
        only_running: bool,
        rid: Option<String>,
    ) -> Result<Vec<WorkflowTaskDto>, AppError> {
        if tasks.is_empty() {
            return Ok(vec![]);
        }
        let inst_ids: Vec<Uuid> = tasks
            .iter()
            .map(|t| t.instance_id)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let insts = WorkflowRepository::find_instances_by_ids(db, &inst_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let inst_map: HashMap<Uuid, workflow_instances::Model> =
            insts.into_iter().map(|i| (i.id, i)).collect();

        let def_ids: Vec<Uuid> = inst_map
            .values()
            .map(|i| i.definition_id)
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        let defs = WorkflowRepository::find_definitions_by_ids(db, &def_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let def_map: HashMap<Uuid, workflow_definitions::Model> =
            defs.into_iter().map(|d| (d.id, d)).collect();

        let mut user_id_set = BTreeSet::new();
        let mut store_id_set = BTreeSet::new();
        let mut daily_id_set = BTreeSet::new();
        for inst in inst_map.values() {
            if let Some(u) = inst.submitted_by {
                user_id_set.insert(u);
            }
            if let Some(s) = inst.store_id {
                store_id_set.insert(s);
            }
            if inst.biz_type == BIZ_TYPE_BUSINESS_DAILY {
                daily_id_set.insert(inst.biz_id);
            }
        }
        for t in &tasks {
            if let Some(u) = t.assignee_user_id {
                user_id_set.insert(u);
            }
        }

        let user_ids: Vec<Uuid> = user_id_set.into_iter().collect();
        let store_ids: Vec<Uuid> = store_id_set.into_iter().collect();
        let daily_ids: Vec<Uuid> = daily_id_set.into_iter().collect();

        let user_names = WorkflowRepository::find_user_display_names(db, &user_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let store_names = WorkflowRepository::find_store_names(db, &store_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;
        let dailies = WorkflowRepository::find_daily_by_ids(db, &daily_ids)
            .await
            .map_err(|_| AppError::Internal {
                request_id: rid.clone(),
            })?;

        let mut items = Vec::with_capacity(tasks.len());
        for t in tasks {
            let Some(inst) = inst_map.get(&t.instance_id) else {
                continue;
            };
            if only_running && inst.status != "RUNNING" {
                continue;
            }
            let def = def_map.get(&inst.definition_id);
            let daily = if inst.biz_type == BIZ_TYPE_BUSINESS_DAILY {
                dailies.get(&inst.biz_id)
            } else {
                None
            };
            let can_handle = t.status == "PENDING"
                && inst.status == "RUNNING"
                && inst.submitted_by != Some(actor_id)
                && is_actor_matched(&t, actor_id, role_codes);
            items.push(WorkflowTaskDto {
                id: t.id,
                instance_id: t.instance_id,
                flow_code: def.map(|d| d.flow_code.clone()),
                flow_name: def.map(|d| d.flow_name.clone()),
                definition_version: Some(inst.definition_version),
                biz_type: inst.biz_type.clone(),
                biz_id: inst.biz_id,
                biz_date: daily.map(|d| d.business_date.to_string()),
                store_id: inst.store_id,
                store_name: inst.store_id.and_then(|s| store_names.get(&s).cloned()),
                submitted_by: inst.submitted_by,
                submitted_by_name: inst.submitted_by.and_then(|u| user_names.get(&u).cloned()),
                node_order: t.node_order,
                node_name: t.node_name_snapshot,
                approver_type: t.approver_type,
                approver_ref: t.approver_ref,
                scope_mode: t.scope_mode,
                assignee_user_id: t.assignee_user_id,
                assignee_name: t.assignee_user_id.and_then(|u| user_names.get(&u).cloned()),
                instance_status: inst.status.clone(),
                status: t.status,
                comment: t.comment,
                can_handle,
                created_at: t.created_at,
                handled_at: t.handled_at,
            });
        }
        Ok(items)
    }
}
