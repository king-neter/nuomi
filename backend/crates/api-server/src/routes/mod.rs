//! API v1 路由总注册表（挂载前缀 `/api/v1`）。
//! 每个子模块只负责 HTTP 参数接收与权限校验，核心业务逻辑统一委托给对应业务 crate 的 `Service`。

use axum::Router;
use axum::routing::{get, post, put};

use crate::state::AppState;

pub mod audits;
pub mod auth;
pub mod business;
pub mod dashboard;
pub mod dicts;
pub mod excel;
pub mod health;
pub mod me;
pub mod menus;
pub mod reports;
pub mod roles;
pub mod users;

pub fn v1_router() -> Router<AppState> {
    Router::new()
        // Health
        .route("/health", get(health::health_check))
        // Auth & current user
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/auth/me/permissions", get(auth::me_permissions))
        .route("/me/menus", get(me::get_my_menus))
        // Stores & dashboard
        .route("/stores", get(business::list_stores))
        .route("/dashboard/summary", get(dashboard::get_dashboard_summary))
        // Business dailies, lock/unlock & corrections
        .route(
            "/business/dailies",
            get(business::list_dailies).post(business::create_daily),
        )
        .route(
            "/business/dailies/{id}",
            get(business::get_daily).put(business::update_daily),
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
            get(business::get_daily_reviews),
        )
        .route("/business/corrections", get(business::list_corrections))
        .route(
            "/business/corrections/{id}/approve",
            post(business::approve_correction),
        )
        .route(
            "/business/corrections/{id}/reject",
            post(business::reject_correction),
        )
        // Excel imports & exports
        .route(
            "/imports",
            get(excel::list_imports).post(excel::upload_import),
        )
        .route("/imports/{id}", get(excel::get_import))
        .route("/imports/{id}/validate", post(excel::validate_import))
        .route("/imports/{id}/preview", get(excel::preview_import))
        .route("/imports/{id}/confirm", post(excel::confirm_import))
        .route("/imports/{id}/cancel", post(excel::cancel_import))
        .route("/exports/template", get(excel::export_template))
        .route("/exports/daily", get(excel::export_daily))
        .route("/exports/monthly", get(excel::export_monthly))
        // Reports
        .route("/reports/monthly", get(reports::get_monthly_report))
        .route("/reports/overview", get(reports::get_overview_report))
        .route("/reports/trends", get(reports::get_trends_report))
        // Users
        .route("/users", get(users::list_users).post(users::create_user))
        .route("/users/{id}", put(users::update_user))
        .route("/users/{id}/status", put(users::update_user_status))
        .route("/users/{id}/roles", put(users::assign_user_roles))
        // Roles, permissions, data scopes & role menus
        .route("/roles", get(roles::list_roles).post(roles::create_role))
        .route(
            "/roles/{id}",
            put(roles::update_role).delete(roles::delete_role),
        )
        .route("/roles/{id}/copy", post(roles::copy_role))
        .route("/roles/{id}/users", get(roles::list_role_users))
        .route(
            "/roles/{id}/data-scopes",
            get(roles::get_role_data_scopes).put(roles::set_role_data_scopes),
        )
        .route(
            "/roles/{id}/menus",
            get(roles::get_role_menus).put(roles::set_role_menus),
        )
        .route(
            "/roles/{id}/permissions",
            get(roles::get_role_permissions).put(roles::set_role_permissions),
        )
        .route("/permissions", get(roles::list_permissions))
        // Menus (ADMIN & MINIAPP)
        .route("/menus", get(menus::list_menus).post(menus::create_menu))
        .route("/menus/sort", put(menus::sort_menus))
        .route(
            "/menus/{id}",
            put(menus::update_menu).delete(menus::delete_menu),
        )
        .route("/menus/{id}/status", put(menus::update_menu_status))
        // Dictionaries
        .route(
            "/dicts/types",
            get(dicts::list_dict_types).post(dicts::create_dict_type),
        )
        .route(
            "/dicts/types/{id}",
            put(dicts::update_dict_type).delete(dicts::delete_dict_type),
        )
        .route(
            "/dicts/types/{id}/items",
            get(dicts::list_dict_items).post(dicts::create_dict_item),
        )
        .route(
            "/dicts/items/{item_id}",
            put(dicts::update_dict_item).delete(dicts::delete_dict_item),
        )
        .route("/dicts/data/{dict_code}", get(dicts::get_dict_data))
        // Audit logs
        .route("/audit-logs", get(audits::list_audit_logs))
}
