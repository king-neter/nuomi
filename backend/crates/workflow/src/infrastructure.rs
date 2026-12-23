//! 审批流数据访问层（基于 SeaORM 实体，不包含业务策略校验）。

use chrono::Utc;
use nbs_app_core::entities::{
    business_daily, daily_report_reviews, roles, stores, user_roles, users, workflow_definitions,
    workflow_instances, workflow_nodes, workflow_tasks,
};
use sea_orm::sea_query::Expr;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DbErr, EntityTrait, QueryFilter, QueryOrder,
};
use std::collections::HashMap;
use uuid::Uuid;

pub struct WorkflowRepository;

impl WorkflowRepository {
    pub async fn list_definitions<C: ConnectionTrait>(
        conn: &C,
        biz_type: Option<&str>,
        status: Option<&str>,
    ) -> Result<Vec<workflow_definitions::Model>, DbErr> {
        let mut query = workflow_definitions::Entity::find();
        if let Some(bt) = biz_type.filter(|s| !s.trim().is_empty()) {
            query = query.filter(workflow_definitions::Column::BizType.eq(bt.trim()));
        }
        if let Some(st) = status.filter(|s| !s.trim().is_empty()) {
            query = query.filter(workflow_definitions::Column::Status.eq(st.trim()));
        }
        query
            .order_by_asc(workflow_definitions::Column::FlowCode)
            .order_by_desc(workflow_definitions::Column::Version)
            .all(conn)
            .await
    }

    pub async fn find_definition_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<workflow_definitions::Model>, DbErr> {
        workflow_definitions::Entity::find_by_id(id).one(conn).await
    }

    pub async fn find_definitions_by_ids<C: ConnectionTrait>(
        conn: &C,
        ids: &[Uuid],
    ) -> Result<Vec<workflow_definitions::Model>, DbErr> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        workflow_definitions::Entity::find()
            .filter(workflow_definitions::Column::Id.is_in(ids.to_vec()))
            .all(conn)
            .await
    }

    pub async fn find_active_definition_by_biz_type<C: ConnectionTrait>(
        conn: &C,
        biz_type: &str,
    ) -> Result<Option<workflow_definitions::Model>, DbErr> {
        workflow_definitions::Entity::find()
            .filter(workflow_definitions::Column::BizType.eq(biz_type))
            .filter(workflow_definitions::Column::Status.eq("ACTIVE"))
            .order_by_desc(workflow_definitions::Column::Version)
            .one(conn)
            .await
    }

    pub async fn find_max_version_by_flow_code<C: ConnectionTrait>(
        conn: &C,
        flow_code: &str,
    ) -> Result<i32, DbErr> {
        let model = workflow_definitions::Entity::find()
            .filter(workflow_definitions::Column::FlowCode.eq(flow_code))
            .order_by_desc(workflow_definitions::Column::Version)
            .one(conn)
            .await?;
        Ok(model.map(|m| m.version).unwrap_or(0))
    }

    pub async fn disable_active_by_flow_code<C: ConnectionTrait>(
        conn: &C,
        flow_code: &str,
    ) -> Result<u64, DbErr> {
        let res = workflow_definitions::Entity::update_many()
            .col_expr(
                workflow_definitions::Column::Status,
                Expr::value("DISABLED".to_owned()),
            )
            .col_expr(
                workflow_definitions::Column::UpdatedAt,
                Expr::value(Utc::now()),
            )
            .filter(workflow_definitions::Column::FlowCode.eq(flow_code))
            .filter(workflow_definitions::Column::Status.eq("ACTIVE"))
            .exec(conn)
            .await?;
        Ok(res.rows_affected)
    }

    pub async fn insert_definition<C: ConnectionTrait>(
        conn: &C,
        model: workflow_definitions::ActiveModel,
    ) -> Result<workflow_definitions::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn list_nodes_by_definition<C: ConnectionTrait>(
        conn: &C,
        definition_id: Uuid,
    ) -> Result<Vec<workflow_nodes::Model>, DbErr> {
        workflow_nodes::Entity::find()
            .filter(workflow_nodes::Column::DefinitionId.eq(definition_id))
            .order_by_asc(workflow_nodes::Column::NodeOrder)
            .all(conn)
            .await
    }

    pub async fn list_nodes_by_definitions<C: ConnectionTrait>(
        conn: &C,
        definition_ids: &[Uuid],
    ) -> Result<Vec<workflow_nodes::Model>, DbErr> {
        if definition_ids.is_empty() {
            return Ok(vec![]);
        }
        workflow_nodes::Entity::find()
            .filter(workflow_nodes::Column::DefinitionId.is_in(definition_ids.to_vec()))
            .order_by_asc(workflow_nodes::Column::DefinitionId)
            .order_by_asc(workflow_nodes::Column::NodeOrder)
            .all(conn)
            .await
    }

    pub async fn insert_node<C: ConnectionTrait>(
        conn: &C,
        model: workflow_nodes::ActiveModel,
    ) -> Result<workflow_nodes::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn find_running_instance<C: ConnectionTrait>(
        conn: &C,
        biz_type: &str,
        biz_id: Uuid,
    ) -> Result<Option<workflow_instances::Model>, DbErr> {
        workflow_instances::Entity::find()
            .filter(workflow_instances::Column::BizType.eq(biz_type))
            .filter(workflow_instances::Column::BizId.eq(biz_id))
            .filter(workflow_instances::Column::Status.eq("RUNNING"))
            .one(conn)
            .await
    }

    pub async fn find_instance_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<workflow_instances::Model>, DbErr> {
        workflow_instances::Entity::find_by_id(id).one(conn).await
    }

    pub async fn find_instances_by_ids<C: ConnectionTrait>(
        conn: &C,
        ids: &[Uuid],
    ) -> Result<Vec<workflow_instances::Model>, DbErr> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        workflow_instances::Entity::find()
            .filter(workflow_instances::Column::Id.is_in(ids.to_vec()))
            .all(conn)
            .await
    }

    pub async fn list_instances_by_biz<C: ConnectionTrait>(
        conn: &C,
        biz_type: &str,
        biz_id: Uuid,
    ) -> Result<Vec<workflow_instances::Model>, DbErr> {
        workflow_instances::Entity::find()
            .filter(workflow_instances::Column::BizType.eq(biz_type))
            .filter(workflow_instances::Column::BizId.eq(biz_id))
            .order_by_desc(workflow_instances::Column::StartedAt)
            .all(conn)
            .await
    }

    pub async fn insert_instance<C: ConnectionTrait>(
        conn: &C,
        model: workflow_instances::ActiveModel,
    ) -> Result<workflow_instances::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update_instance<C: ConnectionTrait>(
        conn: &C,
        model: workflow_instances::ActiveModel,
    ) -> Result<workflow_instances::Model, DbErr> {
        model.update(conn).await
    }

    pub async fn find_task_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<workflow_tasks::Model>, DbErr> {
        workflow_tasks::Entity::find_by_id(id).one(conn).await
    }

    pub async fn list_tasks_by_instance<C: ConnectionTrait>(
        conn: &C,
        instance_id: Uuid,
    ) -> Result<Vec<workflow_tasks::Model>, DbErr> {
        workflow_tasks::Entity::find()
            .filter(workflow_tasks::Column::InstanceId.eq(instance_id))
            .order_by_asc(workflow_tasks::Column::NodeOrder)
            .order_by_asc(workflow_tasks::Column::CreatedAt)
            .all(conn)
            .await
    }

    pub async fn list_tasks_by_instances<C: ConnectionTrait>(
        conn: &C,
        instance_ids: &[Uuid],
    ) -> Result<Vec<workflow_tasks::Model>, DbErr> {
        if instance_ids.is_empty() {
            return Ok(vec![]);
        }
        workflow_tasks::Entity::find()
            .filter(workflow_tasks::Column::InstanceId.is_in(instance_ids.to_vec()))
            .order_by_asc(workflow_tasks::Column::NodeOrder)
            .order_by_asc(workflow_tasks::Column::CreatedAt)
            .all(conn)
            .await
    }

    pub async fn list_pending_tasks<C: ConnectionTrait>(
        conn: &C,
    ) -> Result<Vec<workflow_tasks::Model>, DbErr> {
        workflow_tasks::Entity::find()
            .filter(workflow_tasks::Column::Status.eq("PENDING"))
            .order_by_desc(workflow_tasks::Column::CreatedAt)
            .all(conn)
            .await
    }

    pub async fn list_done_tasks<C: ConnectionTrait>(
        conn: &C,
        assignee_user_id: Option<Uuid>,
    ) -> Result<Vec<workflow_tasks::Model>, DbErr> {
        let mut query = workflow_tasks::Entity::find()
            .filter(workflow_tasks::Column::Status.is_in(["APPROVED", "REJECTED", "CANCELLED"]));
        if let Some(uid) = assignee_user_id {
            query = query.filter(workflow_tasks::Column::AssigneeUserId.eq(uid));
        }
        query
            .order_by_desc(workflow_tasks::Column::HandledAt)
            .order_by_desc(workflow_tasks::Column::CreatedAt)
            .all(conn)
            .await
    }

    pub async fn insert_task<C: ConnectionTrait>(
        conn: &C,
        model: workflow_tasks::ActiveModel,
    ) -> Result<workflow_tasks::Model, DbErr> {
        model.insert(conn).await
    }

    pub async fn update_task<C: ConnectionTrait>(
        conn: &C,
        model: workflow_tasks::ActiveModel,
    ) -> Result<workflow_tasks::Model, DbErr> {
        model.update(conn).await
    }

    pub async fn cancel_pending_tasks_by_instance<C: ConnectionTrait>(
        conn: &C,
        instance_id: Uuid,
        exclude_task_id: Option<Uuid>,
        comment: Option<&str>,
    ) -> Result<u64, DbErr> {
        let mut updater = workflow_tasks::Entity::update_many()
            .col_expr(
                workflow_tasks::Column::Status,
                Expr::value("CANCELLED".to_owned()),
            )
            .col_expr(
                workflow_tasks::Column::HandledAt,
                Expr::value(Some(Utc::now())),
            )
            .filter(workflow_tasks::Column::InstanceId.eq(instance_id))
            .filter(workflow_tasks::Column::Status.eq("PENDING"));
        if let Some(ex) = exclude_task_id {
            updater = updater.filter(workflow_tasks::Column::Id.ne(ex));
        }
        if let Some(c) = comment {
            updater = updater.col_expr(
                workflow_tasks::Column::Comment,
                Expr::value(Some(c.to_owned())),
            );
        }
        let res = updater.exec(conn).await?;
        Ok(res.rows_affected)
    }

    pub async fn cancel_pending_tasks_by_node<C: ConnectionTrait>(
        conn: &C,
        instance_id: Uuid,
        node_order: i32,
        exclude_task_id: Uuid,
    ) -> Result<u64, DbErr> {
        let res = workflow_tasks::Entity::update_many()
            .col_expr(
                workflow_tasks::Column::Status,
                Expr::value("CANCELLED".to_owned()),
            )
            .col_expr(
                workflow_tasks::Column::HandledAt,
                Expr::value(Some(Utc::now())),
            )
            .filter(workflow_tasks::Column::InstanceId.eq(instance_id))
            .filter(workflow_tasks::Column::NodeOrder.eq(node_order))
            .filter(workflow_tasks::Column::Status.eq("PENDING"))
            .filter(workflow_tasks::Column::Id.ne(exclude_task_id))
            .exec(conn)
            .await?;
        Ok(res.rows_affected)
    }

    pub async fn find_active_user_ids_by_role_code<C: ConnectionTrait>(
        conn: &C,
        role_code: &str,
    ) -> Result<Vec<Uuid>, DbErr> {
        let role = roles::Entity::find()
            .filter(roles::Column::RoleCode.eq(role_code))
            .filter(roles::Column::Status.eq("ACTIVE"))
            .one(conn)
            .await?;
        let Some(role) = role else {
            return Ok(vec![]);
        };
        let binds = user_roles::Entity::find()
            .filter(user_roles::Column::RoleId.eq(role.id))
            .all(conn)
            .await?;
        let user_ids: Vec<Uuid> = binds.into_iter().map(|b| b.user_id).collect();
        if user_ids.is_empty() {
            return Ok(vec![]);
        }
        let active_users = users::Entity::find()
            .filter(users::Column::Id.is_in(user_ids))
            .filter(users::Column::Status.eq("ACTIVE"))
            .all(conn)
            .await?;
        Ok(active_users.into_iter().map(|u| u.id).collect())
    }

    pub async fn find_user_display_names<C: ConnectionTrait>(
        conn: &C,
        ids: &[Uuid],
    ) -> Result<HashMap<Uuid, String>, DbErr> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = users::Entity::find()
            .filter(users::Column::Id.is_in(ids.to_vec()))
            .all(conn)
            .await?;
        Ok(rows
            .into_iter()
            .map(|u| (u.id, u.real_name.unwrap_or(u.username)))
            .collect())
    }

    pub async fn find_store_names<C: ConnectionTrait>(
        conn: &C,
        ids: &[Uuid],
    ) -> Result<HashMap<Uuid, String>, DbErr> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = stores::Entity::find()
            .filter(stores::Column::Id.is_in(ids.to_vec()))
            .all(conn)
            .await?;
        Ok(rows.into_iter().map(|s| (s.id, s.store_name)).collect())
    }

    pub async fn find_daily_by_ids<C: ConnectionTrait>(
        conn: &C,
        ids: &[Uuid],
    ) -> Result<HashMap<Uuid, business_daily::Model>, DbErr> {
        if ids.is_empty() {
            return Ok(HashMap::new());
        }
        let rows = business_daily::Entity::find()
            .filter(business_daily::Column::Id.is_in(ids.to_vec()))
            .all(conn)
            .await?;
        Ok(rows.into_iter().map(|d| (d.id, d)).collect())
    }

    pub async fn find_daily_by_id<C: ConnectionTrait>(
        conn: &C,
        id: Uuid,
    ) -> Result<Option<business_daily::Model>, DbErr> {
        business_daily::Entity::find_by_id(id).one(conn).await
    }

    pub async fn update_daily_after_workflow<C: ConnectionTrait>(
        conn: &C,
        daily_id: Uuid,
        to_status: &str,
        actor_id: Uuid,
        approved: bool,
    ) -> Result<u64, DbErr> {
        let now = Utc::now();
        let mut updater = business_daily::Entity::update_many()
            .col_expr(
                business_daily::Column::Status,
                Expr::value(to_status.to_owned()),
            )
            .col_expr(
                business_daily::Column::Version,
                Expr::col(business_daily::Column::Version).add(1),
            )
            .col_expr(business_daily::Column::UpdatedAt, Expr::value(now))
            .filter(business_daily::Column::Id.eq(daily_id))
            .filter(business_daily::Column::Status.eq("PENDING_REVIEW"));
        if approved {
            updater = updater
                .col_expr(
                    business_daily::Column::ApprovedBy,
                    Expr::value(Some(actor_id)),
                )
                .col_expr(business_daily::Column::ApprovedAt, Expr::value(Some(now)));
        }
        let res = updater.exec(conn).await?;
        Ok(res.rows_affected)
    }

    pub async fn insert_daily_review<C: ConnectionTrait>(
        conn: &C,
        model: daily_report_reviews::ActiveModel,
    ) -> Result<daily_report_reviews::Model, DbErr> {
        model.insert(conn).await
    }
}
