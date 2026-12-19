//! NBS 双端动态菜单领域规则（NBS-009，设计基线 V1.2 第 4.5、7、15.4 节）。
//!
//! **重要安全边界：菜单可见性与 API 授权分离。**
//! 本模块构建的菜单树仅用于控制 React 管理后台与 uni-app 小程序的导航展示，
//! 绝对不能替代后端 API 的认证、权限编码与数据范围强制校验。
//!
//! 此外，`component_key` 只能引用前端构建产物中已静态注册的本地白名单标识；
//! 任何未知 `component_key` 均会被拒绝并写入 `rejected_entries` 供服务端审计记录。

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// 菜单所属平台（对应 `menus.platform`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuPlatform {
    Admin,
    Miniapp,
}

impl MenuPlatform {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Admin => "ADMIN",
            Self::Miniapp => "MINIAPP",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, MenuDomainError> {
        match raw {
            "ADMIN" => Ok(Self::Admin),
            "MINIAPP" => Ok(Self::Miniapp),
            other => Err(MenuDomainError::InvalidPlatform(other.to_owned())),
        }
    }
}

/// 菜单节点类型（对应 `menus.menu_type`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuType {
    Directory,
    Menu,
    Page,
    Action,
}

impl MenuType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Directory => "DIRECTORY",
            Self::Menu => "MENU",
            Self::Page => "PAGE",
            Self::Action => "ACTION",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, MenuDomainError> {
        match raw {
            "DIRECTORY" => Ok(Self::Directory),
            "MENU" => Ok(Self::Menu),
            "PAGE" => Ok(Self::Page),
            "ACTION" => Ok(Self::Action),
            other => Err(MenuDomainError::InvalidMenuType(other.to_owned())),
        }
    }
}

/// 设计基线第 7.3 节约定的小程序静态页面标识参考白名单。
pub const DEFAULT_MINIAPP_COMPONENT_KEYS: [&str; 6] = [
    "mini.home",
    "mini.daily.edit",
    "mini.daily.mine",
    "mini.daily.review",
    "mini.report",
    "mini.profile",
];

/// 菜单领域错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuDomainError {
    InvalidPlatform(String),
    InvalidMenuType(String),
    UnknownComponentKey {
        menu_code: String,
        component_key: String,
    },
    MissingComponentKey {
        menu_code: String,
    },
}

impl fmt::Display for MenuDomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPlatform(p) => write!(f, "非法菜单平台: {p}"),
            Self::InvalidMenuType(t) => write!(f, "非法菜单类型: {t}"),
            Self::UnknownComponentKey {
                menu_code,
                component_key,
            } => write!(
                f,
                "菜单 {menu_code} 引用了未注册的 component_key: {component_key}"
            ),
            Self::MissingComponentKey { menu_code } => {
                write!(f, "菜单 {menu_code} 缺少必需的 component_key")
            }
        }
    }
}

impl std::error::Error for MenuDomainError {}

impl MenuDomainError {
    /// 转换为统一 API 错误响应。
    pub fn to_app_error(&self, request_id: Option<String>) -> nbs_common::AppError {
        nbs_common::AppError::BadRequest {
            code: "MENU_INVALID_CONFIG".to_owned(),
            message: self.to_string(),
            request_id,
        }
    }
}

/// 菜单持久化记录模型（用于构建双端菜单树）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuRecord {
    pub id: String,
    pub parent_id: Option<String>,
    pub platform: MenuPlatform,
    pub menu_code: String,
    pub menu_name: String,
    pub menu_type: MenuType,
    pub route_path: Option<String>,
    pub component_key: Option<String>,
    pub icon: Option<String>,
    pub permission_code: Option<String>,
    pub sort_order: i32,
    pub visible: bool,
    pub enabled: bool,
    pub is_tab: bool,
    pub tab_order: Option<i32>,
}

/// 菜单树返回节点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuNode {
    pub id: String,
    pub menu_code: String,
    pub menu_name: String,
    pub menu_type: MenuType,
    pub route_path: Option<String>,
    pub component_key: Option<String>,
    pub icon: Option<String>,
    pub permission_code: Option<String>,
    pub sort_order: i32,
    pub is_tab: bool,
    pub tab_order: Option<i32>,
    pub children: Vec<MenuNode>,
}

/// 菜单树响应对象（第 7.4 节）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuTreeResponse {
    pub platform: MenuPlatform,
    pub menu_version: u64,
    pub items: Vec<MenuNode>,
}

/// 菜单树构建结果（同时返回被拒绝的非法/未知组件项，供调用方记录告警日志）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MenuTreeBuildResult {
    pub response: MenuTreeResponse,
    pub rejected_entries: Vec<MenuDomainError>,
}

/// 校验 `component_key` 是否命中本地白名单。
pub fn validate_component_key(
    menu_code: &str,
    component_key: &str,
    allowed_component_keys: &BTreeSet<&str>,
) -> Result<(), MenuDomainError> {
    if allowed_component_keys.contains(component_key) {
        Ok(())
    } else {
        Err(MenuDomainError::UnknownComponentKey {
            menu_code: menu_code.to_owned(),
            component_key: component_key.to_owned(),
        })
    }
}

/// 构建过滤并排序后的双端菜单树。
///
/// 过滤规则（全部满足才保留）：
/// 1. `record.platform == platform`
/// 2. `record.enabled && record.visible`
/// 3. 若绑定了 `permission_code`，该编码必须存在于 `user_permissions` 中
/// 4. `component_key` 白名单校验：
///    - 若 `component_key` 非空，必须命中 `allowed_component_keys`；否则拒绝并记录；
///    - 对 `MENU` 与 `PAGE` 节点，`component_key` 缺失亦拒绝并记录。
/// 5. 父节点不可见/被过滤时，其子节点不会被提升到根节点（避免越权暴露子树）。
/// 6. 对不含 `component_key` 且过滤后无子节点的 `DIRECTORY` 自动剪枝。
/// 7. 使用已访问集合防御异常环状引用。
/// 8. 同级节点按 `(sort_order, menu_code)` 稳定排序。
pub fn build_menu_tree(
    platform: MenuPlatform,
    menu_version: u64,
    records: &[MenuRecord],
    user_permissions: &BTreeSet<String>,
    allowed_component_keys: &BTreeSet<&str>,
) -> MenuTreeBuildResult {
    let mut rejected_entries = Vec::new();
    let mut eligible: BTreeMap<&str, &MenuRecord> = BTreeMap::new();

    for rec in records {
        if rec.platform != platform {
            continue;
        }
        if !rec.enabled || !rec.visible {
            continue;
        }
        if let Some(perm) = rec.permission_code.as_deref()
            && !user_permissions.contains(perm)
        {
            continue;
        }

        match (rec.menu_type, rec.component_key.as_deref()) {
            (_, Some(key)) => {
                if let Err(err) =
                    validate_component_key(&rec.menu_code, key, allowed_component_keys)
                {
                    rejected_entries.push(err);
                    continue;
                }
            }
            (MenuType::Menu | MenuType::Page, None) => {
                rejected_entries.push(MenuDomainError::MissingComponentKey {
                    menu_code: rec.menu_code.clone(),
                });
                continue;
            }
            (MenuType::Directory | MenuType::Action, None) => {}
        }

        eligible.insert(rec.id.as_str(), rec);
    }

    let mut children_map: BTreeMap<Option<&str>, Vec<&MenuRecord>> = BTreeMap::new();
    for rec in eligible.values().copied() {
        let parent_key = match rec.parent_id.as_deref() {
            Some(pid) if eligible.contains_key(pid) => Some(pid),
            // 父节点不存在或已被过滤时，不提升至根节点。
            Some(_) => continue,
            None => None,
        };
        children_map.entry(parent_key).or_default().push(rec);
    }

    for siblings in children_map.values_mut() {
        siblings.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.menu_code.cmp(&b.menu_code))
        });
    }

    let mut visiting = BTreeSet::new();
    let items = build_children(None, &children_map, &mut visiting);

    MenuTreeBuildResult {
        response: MenuTreeResponse {
            platform,
            menu_version,
            items,
        },
        rejected_entries,
    }
}

fn build_children<'a>(
    parent_id: Option<&'a str>,
    children_map: &BTreeMap<Option<&'a str>, Vec<&'a MenuRecord>>,
    visiting: &mut BTreeSet<&'a str>,
) -> Vec<MenuNode> {
    let Some(records) = children_map.get(&parent_id) else {
        return Vec::new();
    };

    let mut nodes = Vec::new();
    for rec in records {
        if !visiting.insert(rec.id.as_str()) {
            continue;
        }
        let children = build_children(Some(rec.id.as_str()), children_map, visiting);
        visiting.remove(rec.id.as_str());

        if rec.menu_type == MenuType::Directory
            && rec.component_key.is_none()
            && children.is_empty()
        {
            continue;
        }

        nodes.push(MenuNode {
            id: rec.id.clone(),
            menu_code: rec.menu_code.clone(),
            menu_name: rec.menu_name.clone(),
            menu_type: rec.menu_type,
            route_path: rec.route_path.clone(),
            component_key: rec.component_key.clone(),
            icon: rec.icon.clone(),
            permission_code: rec.permission_code.clone(),
            sort_order: rec.sort_order,
            is_tab: rec.is_tab,
            tab_order: rec.tab_order,
            children,
        });
    }

    nodes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn whitelist(keys: &[&'static str]) -> BTreeSet<&'static str> {
        keys.iter().copied().collect()
    }

    fn page(
        id: &str,
        menu_code: &str,
        component_key: Option<&str>,
        permission_code: Option<&str>,
        sort_order: i32,
    ) -> MenuRecord {
        MenuRecord {
            id: id.to_owned(),
            parent_id: None,
            platform: MenuPlatform::Miniapp,
            menu_code: menu_code.to_owned(),
            menu_name: menu_code.to_owned(),
            menu_type: MenuType::Page,
            route_path: None,
            component_key: component_key.map(str::to_owned),
            icon: None,
            permission_code: permission_code.map(str::to_owned),
            sort_order,
            visible: true,
            enabled: true,
            is_tab: false,
            tab_order: None,
        }
    }

    fn admin_node(
        id: &str,
        parent_id: Option<&str>,
        menu_code: &str,
        menu_type: MenuType,
        component_key: Option<&str>,
        permission_code: Option<&str>,
    ) -> MenuRecord {
        MenuRecord {
            id: id.to_owned(),
            parent_id: parent_id.map(str::to_owned),
            platform: MenuPlatform::Admin,
            menu_code: menu_code.to_owned(),
            menu_name: menu_code.to_owned(),
            menu_type,
            route_path: None,
            component_key: component_key.map(str::to_owned),
            icon: None,
            permission_code: permission_code.map(str::to_owned),
            sort_order: 0,
            visible: true,
            enabled: true,
            is_tab: false,
            tab_order: None,
        }
    }

    #[test]
    fn filters_platform_enabled_visible_permission_and_sorts() {
        let mut hidden = page("3", "mini.hidden", Some("mini.profile"), None, 2);
        hidden.visible = false;
        let mut disabled = page("4", "mini.disabled", Some("mini.daily.edit"), None, 3);
        disabled.enabled = false;
        let records = vec![
            page(
                "1",
                "mini.report",
                Some("mini.report"),
                Some("business:report:daily"),
                20,
            ),
            page("2", "mini.home", Some("mini.home"), None, 1),
            hidden,
            disabled,
            page(
                "5",
                "mini.review",
                Some("mini.daily.review"),
                Some("business:daily:approve"),
                4,
            ),
            admin_node(
                "6",
                None,
                "admin.dashboard",
                MenuType::Menu,
                Some("admin.dashboard"),
                None,
            ),
        ];

        let perms: BTreeSet<String> = ["business:report:daily".to_owned()].into_iter().collect();
        let allowed = whitelist(&DEFAULT_MINIAPP_COMPONENT_KEYS);

        let result = build_menu_tree(MenuPlatform::Miniapp, 12, &records, &perms, &allowed);
        assert!(result.rejected_entries.is_empty());
        assert_eq!(result.response.menu_version, 12);
        let codes: Vec<&str> = result
            .response
            .items
            .iter()
            .map(|n| n.menu_code.as_str())
            .collect();
        assert_eq!(codes, vec!["mini.home", "mini.report"]);
    }

    #[test]
    fn rejects_unknown_and_missing_component_keys() {
        let records = vec![
            page("1", "mini.evil", Some("../arbitrary/dynamic.vue"), None, 1),
            page("2", "mini.nokey", None, None, 2),
            page("3", "mini.home", Some("mini.home"), None, 3),
        ];

        let allowed = whitelist(&DEFAULT_MINIAPP_COMPONENT_KEYS);
        let result = build_menu_tree(
            MenuPlatform::Miniapp,
            1,
            &records,
            &BTreeSet::new(),
            &allowed,
        );

        assert_eq!(result.response.items.len(), 1);
        assert_eq!(result.response.items[0].menu_code, "mini.home");
        assert_eq!(
            result.rejected_entries,
            vec![
                MenuDomainError::UnknownComponentKey {
                    menu_code: "mini.evil".to_owned(),
                    component_key: "../arbitrary/dynamic.vue".to_owned(),
                },
                MenuDomainError::MissingComponentKey {
                    menu_code: "mini.nokey".to_owned(),
                },
            ]
        );
    }

    #[test]
    fn prunes_empty_directory_and_never_promotes_orphaned_children() {
        let mut dir_disabled = admin_node(
            "dir-disabled",
            None,
            "dir.disabled",
            MenuType::Directory,
            None,
            None,
        );
        dir_disabled.enabled = false;
        let records = vec![
            admin_node(
                "dir-empty",
                None,
                "dir.empty",
                MenuType::Directory,
                None,
                None,
            ),
            admin_node(
                "child-denied",
                Some("dir-empty"),
                "admin.secret",
                MenuType::Menu,
                Some("admin.secret"),
                Some("system:role:delete"),
            ),
            dir_disabled,
            admin_node(
                "child-of-disabled",
                Some("dir-disabled"),
                "admin.child",
                MenuType::Menu,
                Some("admin.child"),
                None,
            ),
        ];

        let allowed = whitelist(&["admin.secret", "admin.child"]);
        let result = build_menu_tree(MenuPlatform::Admin, 3, &records, &BTreeSet::new(), &allowed);
        assert!(result.response.items.is_empty());
        assert!(result.rejected_entries.is_empty());
    }

    #[test]
    fn builds_nested_directory_and_handles_cycles_safely() {
        let mut users = admin_node(
            "users",
            Some("dir"),
            "admin.users",
            MenuType::Menu,
            Some("admin.users"),
            Some("system:user:list"),
        );
        users.sort_order = 2;
        let mut roles = admin_node(
            "roles",
            Some("dir"),
            "admin.roles",
            MenuType::Menu,
            Some("admin.roles"),
            Some("system:role:list"),
        );
        roles.sort_order = 1;
        let records = vec![
            admin_node("dir", None, "admin.system", MenuType::Directory, None, None),
            users,
            roles,
            // 畸形环状引用不应导致栈溢出
            admin_node(
                "cyc-a",
                Some("cyc-b"),
                "cyc.a",
                MenuType::Directory,
                None,
                None,
            ),
            admin_node(
                "cyc-b",
                Some("cyc-a"),
                "cyc.b",
                MenuType::Directory,
                None,
                None,
            ),
        ];

        let perms: BTreeSet<String> =
            ["system:user:list".to_owned(), "system:role:list".to_owned()]
                .into_iter()
                .collect();
        let allowed = whitelist(&["admin.users", "admin.roles"]);

        let result = build_menu_tree(MenuPlatform::Admin, 5, &records, &perms, &allowed);
        assert_eq!(result.response.items.len(), 1);
        let child_codes: Vec<&str> = result.response.items[0]
            .children
            .iter()
            .map(|c| c.menu_code.as_str())
            .collect();
        assert_eq!(child_codes, vec!["admin.roles", "admin.users"]);
    }
}
