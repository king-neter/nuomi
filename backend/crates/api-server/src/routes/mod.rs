//! API v1 路由总注册表（挂载前缀 `/api/v1`）。
//! 规范约定：所有业务、管理与健康检查接口统一使用 `POST` 方法；
//! 同一资源的不同操作通过路径动作后缀区分（如 `/list`、`/create`、`/detail`、`/update`、`/delete`）。
//!
//! 同时按业务域拆分为 4 个独立子路由器，供微服务模式（`identity-service` / `dict-service` /
//! `workflow-service` / `business-service`）与过渡期单体（`api-server`）共同复用，避免重复维护路由。

use axum::Router;
use axum::routing::post;

use crate::state::AppState;

pub mod audits;
pub mod auth;
pub mod business;
pub mod daily_export;
pub mod dashboard;
pub mod dicts;
pub mod health;
pub mod me;
pub mod menus;
pub mod reports;
pub mod roles;
pub mod users;
pub mod workflows;

/// 身份认证、用户、角色权限、菜单与审计查询路由（`identity-service`）。
pub fn identity_v1_router() -> Router<AppState> {
    Router::new()
        // Auth & current user
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", post(auth::me))
        .route("/auth/me/permissions", post(auth::me_permissions))
        .route("/me/menus", post(me::get_my_menus))
        // Users
        .route("/users/list", post(users::list_users))
        .route("/users/create", post(users::create_user))
        .route("/users/{id}/update", post(users::update_user))
        .route("/users/{id}/status", post(users::update_user_status))
        .route("/users/{id}/roles", post(users::assign_user_roles))
        // Roles, permissions, data scopes & role menus
        .route("/roles/list", post(roles::list_roles))
        .route("/roles/create", post(roles::create_role))
        .route("/roles/{id}/update", post(roles::update_role))
        .route("/roles/{id}/delete", post(roles::delete_role))
        .route("/roles/{id}/copy", post(roles::copy_role))
        .route("/roles/{id}/users", post(roles::list_role_users))
        .route(
            "/roles/{id}/data-scopes/get",
            post(roles::get_role_data_scopes),
        )
        .route(
            "/roles/{id}/data-scopes/set",
            post(roles::set_role_data_scopes),
        )
        .route("/roles/{id}/menus/get", post(roles::get_role_menus))
        .route("/roles/{id}/menus/set", post(roles::set_role_menus))
        .route(
            "/roles/{id}/permissions/get",
            post(roles::get_role_permissions),
        )
        .route(
            "/roles/{id}/permissions/set",
            post(roles::set_role_permissions),
        )
        .route("/permissions", post(roles::list_permissions))
        // Menus (ADMIN & MINIAPP)
        .route("/menus/list", post(menus::list_menus))
        .route("/menus/create", post(menus::create_menu))
        .route("/menus/sort", post(menus::sort_menus))
        .route("/menus/{id}/update", post(menus::update_menu))
        .route("/menus/{id}/delete", post(menus::delete_menu))
        .route("/menus/{id}/status", post(menus::update_menu_status))
        // Audit logs
        .route("/audit-logs", post(audits::list_audit_logs))
}

/// 数据字典管理路由（`dict-service`）。
pub fn dict_v1_router() -> Router<AppState> {
    Router::new()
        .route("/dicts/types/list", post(dicts::list_dict_types))
        .route("/dicts/types/create", post(dicts::create_dict_type))
        .route("/dicts/types/{id}/update", post(dicts::update_dict_type))
        .route("/dicts/types/{id}/delete", post(dicts::delete_dict_type))
        .route("/dicts/types/{id}/items/list", post(dicts::list_dict_items))
        .route(
            "/dicts/types/{id}/items/create",
            post(dicts::create_dict_item),
        )
        .route(
            "/dicts/items/{item_id}/update",
            post(dicts::update_dict_item),
        )
        .route(
            "/dicts/items/{item_id}/delete",
            post(dicts::delete_dict_item),
        )
        .route("/dicts/data/{dict_code}", post(dicts::get_dict_data))
}

/// 审批流程定义与待办任务路由（`workflow-service`）。
pub fn workflow_v1_router() -> Router<AppState> {
    Router::new()
        .route(
            "/workflows/definitions/list",
            post(workflows::list_definitions),
        )
        .route(
            "/workflows/definitions/create",
            post(workflows::create_definition),
        )
        .route(
            "/workflows/definitions/{id}/update",
            post(workflows::update_definition),
        )
        .route(
            "/workflows/tasks/pending",
            post(workflows::list_pending_tasks),
        )
        .route("/workflows/tasks/done", post(workflows::list_done_tasks))
        .route(
            "/workflows/tasks/{id}/approve",
            post(workflows::approve_task),
        )
        .route("/workflows/tasks/{id}/reject", post(workflows::reject_task))
        .route("/workflows/instances", post(workflows::list_instances))
}

/// 门店、营业日报、总览与运营报表路由（`business-service`）。
pub fn business_v1_router() -> Router<AppState> {
    Router::new()
        .route("/stores", post(business::list_stores))
        .route("/dashboard/summary", post(dashboard::get_dashboard_summary))
        .route("/business/dailies/list", post(business::list_dailies))
        .route("/business/dailies/export", post(business::export_dailies))
        .route("/business/dailies/create", post(business::create_daily))
        .route("/business/dailies/{id}/detail", post(business::get_daily))
        .route(
            "/business/dailies/{id}/update",
            post(business::update_daily),
        )
        .route(
            "/business/dailies/{id}/submit",
            post(business::submit_daily),
        )
        .route(
            "/business/dailies/{id}/withdraw",
            post(business::withdraw_daily),
        )
        .route(
            "/business/dailies/{id}/approve",
            post(business::approve_daily),
        )
        .route(
            "/business/dailies/{id}/reject",
            post(business::reject_daily),
        )
        .route("/business/dailies/{id}/lock", post(business::lock_daily))
        .route(
            "/business/dailies/{id}/unlock",
            post(business::unlock_daily),
        )
        .route(
            "/business/dailies/{id}/corrections",
            post(business::request_correction),
        )
        .route(
            "/business/dailies/{id}/reviews",
            post(business::get_daily_reviews),
        )
        .route("/business/corrections", post(business::list_corrections))
        .route(
            "/business/corrections/{id}/approve",
            post(business::approve_correction),
        )
        .route(
            "/business/corrections/{id}/reject",
            post(business::reject_correction),
        )
        .route("/reports/monthly", post(reports::get_monthly_report))
        .route("/reports/overview", post(reports::get_overview_report))
        .route("/reports/trends", post(reports::get_trends_report))
}

/// 合并全部领域路由（供单体过渡入口 `api-server` 复用）。
pub fn v1_router() -> Router<AppState> {
    Router::new()
        .route("/health", post(health::health_check))
        .merge(identity_v1_router())
        .merge(dict_v1_router())
        .merge(workflow_v1_router())
        .merge(business_v1_router())
}
