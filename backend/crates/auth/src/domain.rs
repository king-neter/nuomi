//! NBS 认证与会话领域规则（NBS-006，设计基线 V1.2 第 4.3、13 节）。
//!
//! 本模块仅包含纯 Rust 领域类型与策略函数，不包含密钥、密码哈希算法实现或 I/O。

use std::fmt;

/// 用户账户状态（对应 `users.status`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UserStatus {
    /// 正常可用。
    Active,
    /// 已禁用；服务端必须立即拒绝后续受保护操作。
    Disabled,
    /// 已锁定（临时锁定或人工锁定）。
    Locked,
}

impl UserStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Active => "ACTIVE",
            Self::Disabled => "DISABLED",
            Self::Locked => "LOCKED",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, AuthDomainError> {
        match raw {
            "ACTIVE" => Ok(Self::Active),
            "DISABLED" => Ok(Self::Disabled),
            "LOCKED" => Ok(Self::Locked),
            other => Err(AuthDomainError::InvalidUserStatus(other.to_owned())),
        }
    }
}

/// 外部身份绑定提供方（对应 `user_identities.provider`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IdentityProvider {
    Wechat,
}

impl IdentityProvider {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Wechat => "WECHAT",
        }
    }
}

/// 登录失败临时锁定策略配置。
///
/// 阈值和锁定时长必须由外部配置传入，禁止在此处硬编码生产密钥或凭据。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockoutPolicy {
    /// 触发锁定的连续失败次数阈值（必须 >= 1）。
    pub max_failed_attempts: u32,
    /// 临时锁定时长，单位：秒（必须 >= 1）。
    pub lock_duration_secs: i64,
}

impl LockoutPolicy {
    pub fn new(max_failed_attempts: u32, lock_duration_secs: i64) -> Result<Self, AuthDomainError> {
        let policy = Self {
            max_failed_attempts,
            lock_duration_secs,
        };
        policy.validate()?;
        Ok(policy)
    }

    pub fn validate(&self) -> Result<(), AuthDomainError> {
        if self.max_failed_attempts == 0 || self.lock_duration_secs <= 0 {
            return Err(AuthDomainError::InvalidLockoutPolicy);
        }
        Ok(())
    }
}

/// 登录失败计数与锁定状态快照。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoginFailureState {
    pub status: UserStatus,
    pub failed_login_count: u32,
    /// 临时锁定截止时间（Unix 秒时间戳）。`None` 表示无定时解锁时间。
    pub locked_until_epoch_secs: Option<i64>,
}

/// 认证领域错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthDomainError {
    InvalidUserStatus(String),
    InvalidLockoutPolicy,
    UserDisabled,
    UserLocked { locked_until_epoch_secs: i64 },
    UserLockedIndefinitely,
}

impl fmt::Display for AuthDomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidUserStatus(v) => write!(f, "非法用户状态: {v}"),
            Self::InvalidLockoutPolicy => {
                write!(f, "锁定策略无效：失败阈值与锁定时长必须大于 0")
            }
            Self::UserDisabled => write!(f, "账户已禁用"),
            Self::UserLocked {
                locked_until_epoch_secs,
            } => write!(f, "账户已锁定，解锁时间戳: {locked_until_epoch_secs}"),
            Self::UserLockedIndefinitely => write!(f, "账户已被锁定"),
        }
    }
}

impl std::error::Error for AuthDomainError {}

impl AuthDomainError {
    /// 转换为统一 API 错误响应（禁止泄露内部细节）。
    pub fn to_app_error(&self, request_id: Option<String>) -> nbs_common::AppError {
        match self {
            Self::InvalidUserStatus(_) | Self::InvalidLockoutPolicy => {
                nbs_common::AppError::BadRequest {
                    code: "AUTH_INVALID_PARAMETER".to_owned(),
                    message: self.to_string(),
                    request_id,
                }
            }
            Self::UserDisabled | Self::UserLocked { .. } | Self::UserLockedIndefinitely => {
                nbs_common::AppError::Forbidden { request_id }
            }
        }
    }
}

/// 判断当前时间是否仍处于临时锁定窗口内。
pub const fn is_temporarily_locked(
    locked_until_epoch_secs: Option<i64>,
    now_epoch_secs: i64,
) -> bool {
    match locked_until_epoch_secs {
        Some(until) => now_epoch_secs < until,
        None => false,
    }
}

/// 校验已有会话访问受保护资源时的账户状态。
///
/// 禁用或锁定中的用户立即拒绝（对应设计基线第 13、15.3 节）。
pub fn ensure_session_active(status: UserStatus) -> Result<(), AuthDomainError> {
    match status {
        UserStatus::Active => Ok(()),
        UserStatus::Disabled => Err(AuthDomainError::UserDisabled),
        UserStatus::Locked => Err(AuthDomainError::UserLockedIndefinitely),
    }
}

/// 校验用户是否允许发起登录。
///
/// - `DISABLED`：一律拒绝。
/// - `LOCKED`：若存在到期时间且 `now_epoch_secs >= locked_until`，允许继续验证（验证成功后由应用层解锁重置）。
/// - `ACTIVE`：防御性检查 `locked_until_epoch_secs`，若仍在锁定窗口内同样拒绝。
pub fn ensure_can_login(
    status: UserStatus,
    locked_until_epoch_secs: Option<i64>,
    now_epoch_secs: i64,
) -> Result<(), AuthDomainError> {
    match status {
        UserStatus::Disabled => Err(AuthDomainError::UserDisabled),
        UserStatus::Locked => match locked_until_epoch_secs {
            Some(until) if now_epoch_secs < until => Err(AuthDomainError::UserLocked {
                locked_until_epoch_secs: until,
            }),
            Some(_) => Ok(()),
            None => Err(AuthDomainError::UserLockedIndefinitely),
        },
        UserStatus::Active => {
            if let Some(until) = locked_until_epoch_secs
                && now_epoch_secs < until
            {
                return Err(AuthDomainError::UserLocked {
                    locked_until_epoch_secs: until,
                });
            }
            Ok(())
        }
    }
}

/// 记录一次登录失败并返回更新后的状态。
///
/// - 若账户为 `DISABLED`，保持 `DISABLED`，不会被降级为 `LOCKED`。
/// - 达到 `policy.max_failed_attempts` 时，将状态切换为 `LOCKED` 并写入锁定截止时间。
pub fn record_failed_login(
    state: &LoginFailureState,
    policy: &LockoutPolicy,
    now_epoch_secs: i64,
) -> Result<LoginFailureState, AuthDomainError> {
    policy.validate()?;

    let next_count = state.failed_login_count.saturating_add(1);
    if state.status == UserStatus::Disabled {
        return Ok(LoginFailureState {
            status: UserStatus::Disabled,
            failed_login_count: next_count,
            locked_until_epoch_secs: state.locked_until_epoch_secs,
        });
    }

    if next_count >= policy.max_failed_attempts {
        Ok(LoginFailureState {
            status: UserStatus::Locked,
            failed_login_count: next_count,
            locked_until_epoch_secs: Some(now_epoch_secs.saturating_add(policy.lock_duration_secs)),
        })
    } else {
        Ok(LoginFailureState {
            status: state.status,
            failed_login_count: next_count,
            locked_until_epoch_secs: state.locked_until_epoch_secs,
        })
    }
}

/// 记录一次登录成功并返回重置后的状态。
///
/// 禁用账户不能通过登录成功被恢复为可用状态。
pub fn record_successful_login(
    state: &LoginFailureState,
) -> Result<LoginFailureState, AuthDomainError> {
    if state.status == UserStatus::Disabled {
        return Err(AuthDomainError::UserDisabled);
    }

    Ok(LoginFailureState {
        status: UserStatus::Active,
        failed_login_count: 0,
        locked_until_epoch_secs: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_status_round_trip() {
        for status in [UserStatus::Active, UserStatus::Disabled, UserStatus::Locked] {
            assert_eq!(UserStatus::parse(status.as_str()), Ok(status));
        }
        assert!(UserStatus::parse("DELETED").is_err());
    }

    #[test]
    fn session_access_rejects_disabled_and_locked_immediately() {
        assert_eq!(ensure_session_active(UserStatus::Active), Ok(()));
        assert_eq!(
            ensure_session_active(UserStatus::Disabled),
            Err(AuthDomainError::UserDisabled)
        );
        assert_eq!(
            ensure_session_active(UserStatus::Locked),
            Err(AuthDomainError::UserLockedIndefinitely)
        );
    }

    #[test]
    fn login_check_respects_lock_expiration_and_defense_in_depth() {
        assert_eq!(ensure_can_login(UserStatus::Active, None, 1_000), Ok(()));
        assert_eq!(
            ensure_can_login(UserStatus::Disabled, Some(500), 1_000),
            Err(AuthDomainError::UserDisabled)
        );
        assert_eq!(
            ensure_can_login(UserStatus::Locked, Some(1_200), 1_000),
            Err(AuthDomainError::UserLocked {
                locked_until_epoch_secs: 1_200
            })
        );
        assert_eq!(
            ensure_can_login(UserStatus::Locked, Some(1_000), 1_000),
            Ok(())
        );
        assert_eq!(
            ensure_can_login(UserStatus::Locked, None, 1_000),
            Err(AuthDomainError::UserLockedIndefinitely)
        );
        assert_eq!(
            ensure_can_login(UserStatus::Active, Some(1_500), 1_000),
            Err(AuthDomainError::UserLocked {
                locked_until_epoch_secs: 1_500
            })
        );
    }

    #[test]
    fn lockout_policy_rejects_invalid_values() {
        assert_eq!(
            LockoutPolicy::new(0, 300),
            Err(AuthDomainError::InvalidLockoutPolicy)
        );
        assert_eq!(
            LockoutPolicy::new(5, 0),
            Err(AuthDomainError::InvalidLockoutPolicy)
        );
        assert_eq!(
            LockoutPolicy::new(5, -60),
            Err(AuthDomainError::InvalidLockoutPolicy)
        );
    }

    #[test]
    fn failed_logins_lock_at_threshold_and_success_resets() {
        let policy = LockoutPolicy::new(3, 600).expect("valid policy");
        let s0 = LoginFailureState {
            status: UserStatus::Active,
            failed_login_count: 0,
            locked_until_epoch_secs: None,
        };

        let s1 = record_failed_login(&s0, &policy, 100).expect("s1");
        assert_eq!(s1.status, UserStatus::Active);
        assert_eq!(s1.failed_login_count, 1);
        assert_eq!(s1.locked_until_epoch_secs, None);

        let s2 = record_failed_login(&s1, &policy, 120).expect("s2");
        assert_eq!(s2.status, UserStatus::Active);
        assert_eq!(s2.failed_login_count, 2);

        let s3 = record_failed_login(&s2, &policy, 150).expect("s3");
        assert_eq!(s3.status, UserStatus::Locked);
        assert_eq!(s3.failed_login_count, 3);
        assert_eq!(s3.locked_until_epoch_secs, Some(750));
        assert!(is_temporarily_locked(s3.locked_until_epoch_secs, 749));
        assert!(!is_temporarily_locked(s3.locked_until_epoch_secs, 750));

        let reset = record_successful_login(&s3).expect("reset");
        assert_eq!(reset, s0);
    }

    #[test]
    fn disabled_account_stays_disabled_on_failed_or_successful_login() {
        let policy = LockoutPolicy::new(1, 300).expect("valid policy");
        let disabled = LoginFailureState {
            status: UserStatus::Disabled,
            failed_login_count: 0,
            locked_until_epoch_secs: None,
        };

        let after_fail = record_failed_login(&disabled, &policy, 1_000).expect("fail");
        assert_eq!(after_fail.status, UserStatus::Disabled);
        assert_eq!(
            record_successful_login(&disabled),
            Err(AuthDomainError::UserDisabled)
        );
    }
}
