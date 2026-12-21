//! NBS RBAC 与数据范围领域规则（NBS-007，设计基线 V1.2 第 4.4、6、15.3 节）。
//!
//! 关键安全原则：
//! - 菜单可见性与 API 授权分离；后端每个受保护接口必须强制执行本模块授权校验。
//! - `DataScope::Custom` 未实现时必须明确拒绝（fail-closed），不得静默扩大权限。
//! - 授权缓存失效或不可用时必须回源数据库，不得默认放行。

use std::collections::BTreeSet;
use std::fmt;

/// 权限编码常量（第 6.1 节全部 32 项，统一格式 `模块:资源:动作`）。
pub mod permissions {
    pub const SYSTEM_USER_LIST: &str = "system:user:list";
    pub const SYSTEM_USER_CREATE: &str = "system:user:create";
    pub const SYSTEM_USER_UPDATE: &str = "system:user:update";
    pub const SYSTEM_USER_DISABLE: &str = "system:user:disable";
    pub const SYSTEM_USER_ASSIGN_ROLE: &str = "system:user:assign-role";
    pub const SYSTEM_ROLE_LIST: &str = "system:role:list";
    pub const SYSTEM_ROLE_CREATE: &str = "system:role:create";
    pub const SYSTEM_ROLE_UPDATE: &str = "system:role:update";
    pub const SYSTEM_ROLE_DELETE: &str = "system:role:delete";
    pub const SYSTEM_ROLE_ASSIGN_PERMISSION: &str = "system:role:assign-permission";
    pub const SYSTEM_PERMISSION_LIST: &str = "system:permission:list";
    pub const SYSTEM_MENU_LIST: &str = "system:menu:list";
    pub const SYSTEM_MENU_CREATE: &str = "system:menu:create";
    pub const SYSTEM_MENU_UPDATE: &str = "system:menu:update";
    pub const SYSTEM_MENU_DELETE: &str = "system:menu:delete";
    pub const SYSTEM_MENU_SORT: &str = "system:menu:sort";
    pub const BUSINESS_DAILY_LIST: &str = "business:daily:list";
    pub const BUSINESS_DAILY_CREATE: &str = "business:daily:create";
    pub const BUSINESS_DAILY_UPDATE: &str = "business:daily:update";
    pub const BUSINESS_DAILY_SUBMIT: &str = "business:daily:submit";
    pub const BUSINESS_DAILY_WITHDRAW: &str = "business:daily:withdraw";
    pub const BUSINESS_DAILY_APPROVE: &str = "business:daily:approve";
    pub const BUSINESS_DAILY_REJECT: &str = "business:daily:reject";
    pub const BUSINESS_DAILY_CORRECT: &str = "business:daily:correct";
    pub const BUSINESS_EXCEL_UPLOAD: &str = "business:excel:upload";
    pub const BUSINESS_EXCEL_VALIDATE: &str = "business:excel:validate";
    pub const BUSINESS_EXCEL_CONFIRM: &str = "business:excel:confirm";
    pub const BUSINESS_EXCEL_EXPORT: &str = "business:excel:export";
    pub const BUSINESS_REPORT_DAILY: &str = "business:report:daily";
    pub const BUSINESS_REPORT_MONTHLY: &str = "business:report:monthly";
    pub const BUSINESS_PURCHASE_CREATE: &str = "business:purchase:create";
    pub const BUSINESS_INVENTORY_MANAGE: &str = "business:inventory:manage";

    pub const ALL: [&str; 32] = [
        SYSTEM_USER_LIST,
        SYSTEM_USER_CREATE,
        SYSTEM_USER_UPDATE,
        SYSTEM_USER_DISABLE,
        SYSTEM_USER_ASSIGN_ROLE,
        SYSTEM_ROLE_LIST,
        SYSTEM_ROLE_CREATE,
        SYSTEM_ROLE_UPDATE,
        SYSTEM_ROLE_DELETE,
        SYSTEM_ROLE_ASSIGN_PERMISSION,
        SYSTEM_PERMISSION_LIST,
        SYSTEM_MENU_LIST,
        SYSTEM_MENU_CREATE,
        SYSTEM_MENU_UPDATE,
        SYSTEM_MENU_DELETE,
        SYSTEM_MENU_SORT,
        BUSINESS_DAILY_LIST,
        BUSINESS_DAILY_CREATE,
        BUSINESS_DAILY_UPDATE,
        BUSINESS_DAILY_SUBMIT,
        BUSINESS_DAILY_WITHDRAW,
        BUSINESS_DAILY_APPROVE,
        BUSINESS_DAILY_REJECT,
        BUSINESS_DAILY_CORRECT,
        BUSINESS_EXCEL_UPLOAD,
        BUSINESS_EXCEL_VALIDATE,
        BUSINESS_EXCEL_CONFIRM,
        BUSINESS_EXCEL_EXPORT,
        BUSINESS_REPORT_DAILY,
        BUSINESS_REPORT_MONTHLY,
        BUSINESS_PURCHASE_CREATE,
        BUSINESS_INVENTORY_MANAGE,
    ];
}

/// 系统初始化角色编码（第 4.4 节）。
pub mod roles {
    pub const SUPER_ADMIN: &str = "SUPER_ADMIN";
    pub const STORE_ADMIN: &str = "STORE_ADMIN";
    pub const STORE_MANAGER: &str = "STORE_MANAGER";
    pub const EMPLOYEE: &str = "EMPLOYEE";
    pub const FINANCE: &str = "FINANCE";

    pub const SYSTEM_INITIAL: [&str; 5] =
        [SUPER_ADMIN, STORE_ADMIN, STORE_MANAGER, EMPLOYEE, FINANCE];
}

/// 授权检查所需的账户状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AccountStatus {
    Active,
    Disabled,
    Locked,
}

/// 数据范围枚举（第 4.4 节：`ALL` / `STORE` / `SELF` / `CUSTOM`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DataScope {
    All,
    Store,
    SelfOnly,
    /// 自定义范围；第一版未实现时必须明确拒绝，严禁静默扩大权限。
    Custom,
}

impl DataScope {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::All => "ALL",
            Self::Store => "STORE",
            Self::SelfOnly => "SELF",
            Self::Custom => "CUSTOM",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, RbacError> {
        match raw {
            "ALL" => Ok(Self::All),
            "STORE" => Ok(Self::Store),
            "SELF" => Ok(Self::SelfOnly),
            "CUSTOM" => Ok(Self::Custom),
            other => Err(RbacError::InvalidDataScope(other.to_owned())),
        }
    }
}

/// 数据范围判定上下文。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataScopeContext<'a> {
    pub actor_user_id: &'a str,
    pub actor_store_ids: &'a [String],
    pub resource_store_id: Option<&'a str>,
    pub resource_owner_user_id: Option<&'a str>,
}

/// 顺序授权判定输入（对应第 6.2 节步骤 1~4）。
#[derive(Debug, Clone)]
pub struct PermissionCheckInput<'a> {
    pub account_status: AccountStatus,
    pub user_permissions: &'a BTreeSet<String>,
    pub required_permission: &'a str,
    pub data_scope: DataScope,
    pub scope_context: DataScopeContext<'a>,
}

/// RBAC 领域错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RbacError {
    InvalidPermissionCode(String),
    InvalidDataScope(String),
    AccountInactive(AccountStatus),
    PermissionDenied { required: String },
    DataScopeDenied { scope: DataScope },
    UnsupportedDataScope,
    ProtectedSystemRole { role_code: String },
    RoleHasAssignedUsers { assigned_count: u64 },
    LastSuperAdminProtected,
}

impl fmt::Display for RbacError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPermissionCode(code) => write!(f, "非法权限编码: {code}"),
            Self::InvalidDataScope(scope) => write!(f, "非法数据范围: {scope}"),
            Self::AccountInactive(status) => write!(f, "账户状态不可用: {status:?}"),
            Self::PermissionDenied { required } => write!(f, "缺少权限: {required}"),
            Self::DataScopeDenied { scope } => write!(f, "超出数据范围: {}", scope.as_str()),
            Self::UnsupportedDataScope => {
                write!(f, "CUSTOM 数据范围暂未实现，已默认拒绝")
            }
            Self::ProtectedSystemRole { role_code } => {
                write!(f, "系统关键角色受保护，禁止删除: {role_code}")
            }
            Self::RoleHasAssignedUsers { assigned_count } => {
                write!(f, "角色仍关联 {assigned_count} 个用户，禁止删除")
            }
            Self::LastSuperAdminProtected => {
                write!(f, "不能删除、降级或禁用最后一个有效超级管理员")
            }
        }
    }
}

impl std::error::Error for RbacError {}

impl RbacError {
    /// 转换为统一 API 错误响应（禁止泄露内部授权配置细节）。
    pub fn to_app_error(&self, request_id: Option<String>) -> nbs_common::AppError {
        match self {
            Self::InvalidPermissionCode(_) | Self::InvalidDataScope(_) => {
                nbs_common::AppError::BadRequest {
                    code: "RBAC_INVALID_PARAMETER".to_owned(),
                    message: self.to_string(),
                    request_id,
                }
            }
            Self::AccountInactive(_)
            | Self::PermissionDenied { .. }
            | Self::DataScopeDenied { .. }
            | Self::UnsupportedDataScope => nbs_common::AppError::Forbidden { request_id },
            Self::ProtectedSystemRole { .. }
            | Self::RoleHasAssignedUsers { .. }
            | Self::LastSuperAdminProtected => nbs_common::AppError::Conflict {
                code: "RBAC_PROTECTED_CONSTRAINT".to_owned(),
                message: self.to_string(),
                request_id,
            },
        }
    }
}

/// 校验权限编码格式是否符合 `module:resource:action`。
///
/// 每段必须非空、以小写 ASCII 字母开头、仅包含小写 ASCII 字母/数字/连字符，且不以连字符结尾。
pub fn validate_permission_code(code: &str) -> Result<(), RbacError> {
    let parts: Vec<&str> = code.split(':').collect();
    if parts.len() != 3 || !parts.iter().all(|seg| is_valid_segment(seg)) {
        return Err(RbacError::InvalidPermissionCode(code.to_owned()));
    }
    Ok(())
}

fn is_valid_segment(segment: &str) -> bool {
    let bytes = segment.as_bytes();
    let Some((&first, rest)) = bytes.split_first() else {
        return false;
    };
    if !first.is_ascii_lowercase() {
        return false;
    }
    if segment.ends_with('-') {
        return false;
    }
    rest.iter()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

/// 判断是否为系统预置的 32 个标准权限编码之一。
pub fn is_known_permission_code(code: &str) -> bool {
    permissions::ALL.contains(&code)
}

/// 判断是否为 5 个系统初始化关键角色编码之一。
pub fn is_system_role_code(role_code: &str) -> bool {
    roles::SYSTEM_INITIAL.contains(&role_code)
}

/// 校验角色是否允许删除（保护系统关键角色 + 检查关联用户）。
pub fn can_delete_role(
    role_code: &str,
    is_system: bool,
    assigned_user_count: u64,
) -> Result<(), RbacError> {
    if is_system || is_system_role_code(role_code) {
        return Err(RbacError::ProtectedSystemRole {
            role_code: role_code.to_owned(),
        });
    }
    if assigned_user_count > 0 {
        return Err(RbacError::RoleHasAssignedUsers {
            assigned_count: assigned_user_count,
        });
    }
    Ok(())
}

/// 最后一个有效超级管理员保护判定（移除 `SUPER_ADMIN` 角色或禁用用户前调用）。
pub fn can_remove_super_admin_assignment(
    target_is_active_super_admin: bool,
    active_super_admin_count: u64,
) -> Result<(), RbacError> {
    if target_is_active_super_admin && active_super_admin_count <= 1 {
        return Err(RbacError::LastSuperAdminProtected);
    }
    Ok(())
}

/// 校验可配置的角色数据范围（写入侧）。
///
/// 第一版仅允许 `ALL` / `STORE` / `SELF`；`CUSTOM` 必须明确拒绝，严禁静默扩大权限。
pub fn validate_assignable_data_scope(raw: &str) -> Result<DataScope, RbacError> {
    let normalized = raw.trim().to_ascii_uppercase();
    let scope = DataScope::parse(&normalized)?;
    if scope == DataScope::Custom {
        return Err(RbacError::UnsupportedDataScope);
    }
    Ok(scope)
}

/// 校验并规范化角色数据范围配置列表（去除首尾空白、统一大写、拒绝空资源编码/重复资源编码/CUSTOM）。
pub fn validate_data_scope_items(
    items: &[(String, String)],
) -> Result<Vec<(String, String)>, RbacError> {
    let mut seen = BTreeSet::new();
    let mut normalized = Vec::with_capacity(items.len());
    for (resource_code, scope_type) in items {
        let res = resource_code.trim();
        if res.is_empty() {
            return Err(RbacError::InvalidDataScope(
                "resource_code 不能为空".to_owned(),
            ));
        }
        if !seen.insert(res.to_owned()) {
            return Err(RbacError::InvalidDataScope(format!(
                "重复的 resource_code: {res}"
            )));
        }
        let scope = validate_assignable_data_scope(scope_type)?;
        normalized.push((res.to_owned(), scope.as_str().to_owned()));
    }
    Ok(normalized)
}

/// 数据范围授权判定。
///
/// `DataScope::Custom` 未实现时明确返回 `Err(RbacError::UnsupportedDataScope)`。
pub fn authorize_data_scope(scope: DataScope, ctx: &DataScopeContext<'_>) -> Result<(), RbacError> {
    match scope {
        DataScope::All => Ok(()),
        DataScope::Store => match ctx.resource_store_id {
            Some(store_id)
                if ctx
                    .actor_store_ids
                    .iter()
                    .any(|allowed| allowed == store_id) =>
            {
                Ok(())
            }
            _ => Err(RbacError::DataScopeDenied { scope }),
        },
        DataScope::SelfOnly => match ctx.resource_owner_user_id {
            Some(owner_id) if owner_id == ctx.actor_user_id => Ok(()),
            _ => Err(RbacError::DataScopeDenied { scope }),
        },
        DataScope::Custom => Err(RbacError::UnsupportedDataScope),
    }
}

/// 顺序授权判定器：
/// 1. 账户状态必须为 `ACTIVE`；
/// 2. 权限编码格式合法且存在于用户权限集合中；
/// 3. 数据范围校验通过（`CUSTOM` 未实现时拒绝）。
pub fn authorize_request(input: &PermissionCheckInput<'_>) -> Result<(), RbacError> {
    if input.account_status != AccountStatus::Active {
        return Err(RbacError::AccountInactive(input.account_status));
    }

    validate_permission_code(input.required_permission)?;
    if !input.user_permissions.contains(input.required_permission) {
        return Err(RbacError::PermissionDenied {
            required: input.required_permission.to_owned(),
        });
    }

    authorize_data_scope(input.data_scope, &input.scope_context)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_permissions(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn all_32_permission_codes_are_unique_and_valid() {
        assert_eq!(permissions::ALL.len(), 32);
        let unique: BTreeSet<&str> = permissions::ALL.iter().copied().collect();
        assert_eq!(unique.len(), 32);

        for code in permissions::ALL {
            assert_eq!(validate_permission_code(code), Ok(()), "code={code}");
            assert!(is_known_permission_code(code));
        }
    }

    #[test]
    fn permission_code_validation_rejects_bad_formats() {
        for invalid in [
            "",
            "system:user",
            "system:user:list:extra",
            "SYSTEM:user:list",
            "system::list",
            "system:user:",
            "system:user:-list",
            "system:user:list-",
            "system:user:list_all",
            "1system:user:list",
            "system:user:list ",
        ] {
            assert!(
                validate_permission_code(invalid).is_err(),
                "should reject {invalid:?}"
            );
        }
    }

    #[test]
    fn system_roles_and_last_super_admin_are_protected() {
        assert_eq!(roles::SYSTEM_INITIAL.len(), 5);
        for role_code in roles::SYSTEM_INITIAL {
            assert!(is_system_role_code(role_code));
            assert_eq!(
                can_delete_role(role_code, false, 0),
                Err(RbacError::ProtectedSystemRole {
                    role_code: role_code.to_owned()
                })
            );
        }

        assert_eq!(
            can_delete_role("CUSTOM_ROLE", true, 0),
            Err(RbacError::ProtectedSystemRole {
                role_code: "CUSTOM_ROLE".to_owned()
            })
        );
        assert_eq!(
            can_delete_role("CUSTOM_ROLE", false, 2),
            Err(RbacError::RoleHasAssignedUsers { assigned_count: 2 })
        );
        assert_eq!(can_delete_role("CUSTOM_ROLE", false, 0), Ok(()));

        assert_eq!(
            can_remove_super_admin_assignment(true, 1),
            Err(RbacError::LastSuperAdminProtected)
        );
        assert_eq!(
            can_remove_super_admin_assignment(true, 0),
            Err(RbacError::LastSuperAdminProtected)
        );
        assert_eq!(can_remove_super_admin_assignment(true, 2), Ok(()));
        assert_eq!(can_remove_super_admin_assignment(false, 1), Ok(()));
    }

    #[test]
    fn data_scope_checks_enforce_boundaries_and_fail_closed_for_custom() {
        let stores = vec!["store-a".to_owned()];
        let ctx = DataScopeContext {
            actor_user_id: "user-1",
            actor_store_ids: &stores,
            resource_store_id: Some("store-a"),
            resource_owner_user_id: Some("user-1"),
        };

        assert_eq!(authorize_data_scope(DataScope::All, &ctx), Ok(()));
        assert_eq!(authorize_data_scope(DataScope::Store, &ctx), Ok(()));
        assert_eq!(authorize_data_scope(DataScope::SelfOnly, &ctx), Ok(()));
        assert_eq!(
            authorize_data_scope(DataScope::Custom, &ctx),
            Err(RbacError::UnsupportedDataScope)
        );

        let other_ctx = DataScopeContext {
            actor_user_id: "user-1",
            actor_store_ids: &stores,
            resource_store_id: Some("store-b"),
            resource_owner_user_id: Some("user-2"),
        };
        assert_eq!(
            authorize_data_scope(DataScope::Store, &other_ctx),
            Err(RbacError::DataScopeDenied {
                scope: DataScope::Store
            })
        );
        assert_eq!(
            authorize_data_scope(DataScope::SelfOnly, &other_ctx),
            Err(RbacError::DataScopeDenied {
                scope: DataScope::SelfOnly
            })
        );
    }

    #[test]
    fn sequential_authorization_checks_status_then_permission_then_scope() {
        let stores = vec!["store-a".to_owned()];
        let perms = sample_permissions(&[permissions::BUSINESS_DAILY_APPROVE]);

        let inactive = PermissionCheckInput {
            account_status: AccountStatus::Disabled,
            user_permissions: &perms,
            required_permission: permissions::BUSINESS_DAILY_APPROVE,
            data_scope: DataScope::Store,
            scope_context: DataScopeContext {
                actor_user_id: "u1",
                actor_store_ids: &stores,
                resource_store_id: Some("store-a"),
                resource_owner_user_id: Some("u2"),
            },
        };
        assert_eq!(
            authorize_request(&inactive),
            Err(RbacError::AccountInactive(AccountStatus::Disabled))
        );

        let missing_perm = PermissionCheckInput {
            account_status: AccountStatus::Active,
            user_permissions: &perms,
            required_permission: permissions::BUSINESS_DAILY_REJECT,
            data_scope: DataScope::Custom,
            scope_context: inactive.scope_context.clone(),
        };
        assert_eq!(
            authorize_request(&missing_perm),
            Err(RbacError::PermissionDenied {
                required: permissions::BUSINESS_DAILY_REJECT.to_owned()
            })
        );

        let custom_scope = PermissionCheckInput {
            account_status: AccountStatus::Active,
            user_permissions: &perms,
            required_permission: permissions::BUSINESS_DAILY_APPROVE,
            data_scope: DataScope::Custom,
            scope_context: inactive.scope_context.clone(),
        };
        assert_eq!(
            authorize_request(&custom_scope),
            Err(RbacError::UnsupportedDataScope)
        );

        let allowed = PermissionCheckInput {
            account_status: AccountStatus::Active,
            user_permissions: &perms,
            required_permission: permissions::BUSINESS_DAILY_APPROVE,
            data_scope: DataScope::Store,
            scope_context: inactive.scope_context,
        };
        assert_eq!(authorize_request(&allowed), Ok(()));
    }

    #[test]
    fn data_scope_round_trip() {
        for scope in [
            DataScope::All,
            DataScope::Store,
            DataScope::SelfOnly,
            DataScope::Custom,
        ] {
            assert_eq!(DataScope::parse(scope.as_str()), Ok(scope));
        }
        assert!(DataScope::parse("DEPT").is_err());
    }

    #[test]
    fn assignable_data_scope_rejects_custom_and_invalid_and_duplicates() {
        assert_eq!(validate_assignable_data_scope("all"), Ok(DataScope::All));
        assert_eq!(
            validate_assignable_data_scope(" STORE "),
            Ok(DataScope::Store)
        );
        assert_eq!(
            validate_assignable_data_scope("self"),
            Ok(DataScope::SelfOnly)
        );
        assert_eq!(
            validate_assignable_data_scope("CUSTOM"),
            Err(RbacError::UnsupportedDataScope)
        );
        assert_eq!(
            validate_assignable_data_scope("custom"),
            Err(RbacError::UnsupportedDataScope)
        );
        assert!(validate_assignable_data_scope("DEPT").is_err());

        let valid = validate_data_scope_items(&[
            (" business:daily ".to_owned(), "store".to_owned()),
            ("business:report".to_owned(), "SELF".to_owned()),
        ])
        .expect("valid scopes");
        assert_eq!(
            valid,
            vec![
                ("business:daily".to_owned(), "STORE".to_owned()),
                ("business:report".to_owned(), "SELF".to_owned()),
            ]
        );

        assert_eq!(
            validate_data_scope_items(&[("business:daily".to_owned(), "CUSTOM".to_owned())]),
            Err(RbacError::UnsupportedDataScope)
        );
        assert!(
            validate_data_scope_items(&[("  ".to_owned(), "ALL".to_owned())]).is_err(),
            "empty resource_code must fail"
        );
        assert!(
            validate_data_scope_items(&[
                ("business:daily".to_owned(), "ALL".to_owned()),
                ("business:daily".to_owned(), "STORE".to_owned()),
            ])
            .is_err(),
            "duplicate resource_code must fail"
        );
    }
}
