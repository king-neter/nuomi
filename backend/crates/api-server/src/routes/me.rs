//! 当前登录用户菜单路由（`GET /me/menus?platform=ADMIN|MINIAPP`）。
//! 按角色菜单绑定关系与权限过滤返回双端动态菜单树。

use axum::Json;
use axum::extract::{Query, State};
use nbs_common::AppError;
use nbs_menu::application::{MeMenusResponse, MenuService};
use serde::Deserialize;

use crate::security::AuthUser;
use crate::state::AppState;

#[derive(Debug, Deserialize)]
pub struct PlatformQuery {
    pub platform: Option<String>,
}

pub async fn get_my_menus(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Query(query): Query<PlatformQuery>,
) -> Result<Json<MeMenusResponse>, AppError> {
    let db = state.require_db(auth_user.request_id.clone())?;
    let res = MenuService::get_my_menus(
        db,
        auth_user.id,
        &auth_user.permissions,
        query.platform.as_deref(),
        auth_user.request_id,
    )
    .await?;
    Ok(Json(res))
}
