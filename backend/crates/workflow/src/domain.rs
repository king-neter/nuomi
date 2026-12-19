//! NBS 日报审核状态机与业务约束（NBS-011，设计基线 V1.2 第 4.6、5.1、5.2、15.2 节）。
//!
//! 强制规则：
//! - 员工不能审核（通过/驳回）自己的日报（同时校验创建者与提交者）。
//! - 驳回必须填写非空原因。
//! - `PENDING_REVIEW` 不可直接编辑。
//! - `APPROVED` 不可普通更新或物理删除，只能走更正申请（`ReportAdjustment`）或月结锁定。
//! - `LOCKED` 只能经受控解锁（必须填写非空原因）。
//! - 所有状态变更与编辑操作均校验乐观锁版本（`expected_version == current_version`）。

use std::fmt;

/// 日报状态（对应 `business_daily.status`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DailyStatus {
    Draft,
    PendingReview,
    Rejected,
    Approved,
    Locked,
}

impl DailyStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::PendingReview => "PENDING_REVIEW",
            Self::Rejected => "REJECTED",
            Self::Approved => "APPROVED",
            Self::Locked => "LOCKED",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, WorkflowError> {
        match raw {
            "DRAFT" => Ok(Self::Draft),
            "PENDING_REVIEW" => Ok(Self::PendingReview),
            "REJECTED" => Ok(Self::Rejected),
            "APPROVED" => Ok(Self::Approved),
            "LOCKED" => Ok(Self::Locked),
            other => Err(WorkflowError::InvalidStatus(other.to_owned())),
        }
    }
}

/// 审核/流转动作（对应 `daily_report_reviews.action`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReviewAction {
    Submit,
    Approve,
    Reject,
    Withdraw,
    Lock,
    Unlock,
}

impl ReviewAction {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Submit => "SUBMIT",
            Self::Approve => "APPROVE",
            Self::Reject => "REJECT",
            Self::Withdraw => "WITHDRAW",
            Self::Lock => "LOCK",
            Self::Unlock => "UNLOCK",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, WorkflowError> {
        match raw {
            "SUBMIT" => Ok(Self::Submit),
            "APPROVE" => Ok(Self::Approve),
            "REJECT" => Ok(Self::Reject),
            "WITHDRAW" => Ok(Self::Withdraw),
            "LOCK" => Ok(Self::Lock),
            "UNLOCK" => Ok(Self::Unlock),
            other => Err(WorkflowError::InvalidAction(other.to_owned())),
        }
    }
}

/// 已审核日报更正申请状态（对应 `report_adjustments.status`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdjustmentStatus {
    Pending,
    Approved,
    Rejected,
}

impl AdjustmentStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Approved => "APPROVED",
            Self::Rejected => "REJECTED",
        }
    }
}

/// 状态迁移请求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionRequest<'a> {
    pub current_status: DailyStatus,
    pub current_version: u32,
    pub expected_version: u32,
    pub action: ReviewAction,
    pub actor_user_id: &'a str,
    pub owner_user_id: &'a str,
    pub submitted_by_user_id: Option<&'a str>,
    pub review_comment: Option<&'a str>,
}

/// 状态迁移输出（供应用层在同一数据库事务内更新状态并写 `daily_report_reviews`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionOutcome {
    pub from_status: DailyStatus,
    pub to_status: DailyStatus,
    pub action: ReviewAction,
    pub next_version: u32,
    pub review_comment: Option<String>,
    pub requires_review_log: bool,
}

/// 工作流领域错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkflowError {
    InvalidStatus(String),
    InvalidAction(String),
    VersionConflict {
        expected: u32,
        current: u32,
    },
    VersionOverflow,
    InvalidTransition {
        from: DailyStatus,
        action: ReviewAction,
    },
    SelfReviewNotAllowed,
    RejectReasonRequired,
    UnlockReasonRequired,
    EditNotAllowedInPendingReview,
    ApprovedRecordImmutable,
    LockedRecordImmutable,
    ApprovedRecordCannotBeDeleted,
    DeleteNotAllowedInPendingReview,
    AdjustmentOnlyForApproved {
        status: DailyStatus,
    },
}

impl fmt::Display for WorkflowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStatus(s) => write!(f, "非法日报状态: {s}"),
            Self::InvalidAction(a) => write!(f, "非法流转动作: {a}"),
            Self::VersionConflict { expected, current } => {
                write!(f, "版本冲突：期望版本 {expected}，当前版本 {current}")
            }
            Self::VersionOverflow => write!(f, "版本号溢出"),
            Self::InvalidTransition { from, action } => {
                write!(
                    f,
                    "不允许的状态迁移：{} 执行 {}",
                    from.as_str(),
                    action.as_str()
                )
            }
            Self::SelfReviewNotAllowed => write!(f, "员工不能审核自己创建或提交的日报"),
            Self::RejectReasonRequired => write!(f, "驳回日报必须填写非空原因"),
            Self::UnlockReasonRequired => write!(f, "受控解锁必须填写非空原因"),
            Self::EditNotAllowedInPendingReview => write!(f, "待审核日报不可直接编辑"),
            Self::ApprovedRecordImmutable => {
                write!(f, "已审核日报不可普通更新，请发起更正申请")
            }
            Self::LockedRecordImmutable => write!(f, "已锁定日报不可修改，必须先经受控解锁"),
            Self::ApprovedRecordCannotBeDeleted => write!(f, "已审核日报禁止物理删除"),
            Self::DeleteNotAllowedInPendingReview => write!(f, "待审核日报不可删除"),
            Self::AdjustmentOnlyForApproved { status } => {
                write!(
                    f,
                    "仅 APPROVED 状态可发起更正申请，当前状态: {}",
                    status.as_str()
                )
            }
        }
    }
}

impl std::error::Error for WorkflowError {}

impl WorkflowError {
    /// 转换为统一 API 错误响应。
    pub fn to_app_error(&self, request_id: Option<String>) -> nbs_common::AppError {
        match self {
            Self::InvalidStatus(_)
            | Self::InvalidAction(_)
            | Self::RejectReasonRequired
            | Self::UnlockReasonRequired => nbs_common::AppError::BadRequest {
                code: "WORKFLOW_BAD_REQUEST".to_owned(),
                message: self.to_string(),
                request_id,
            },
            Self::SelfReviewNotAllowed => nbs_common::AppError::Forbidden { request_id },
            Self::VersionConflict { .. } => nbs_common::AppError::Conflict {
                code: "VERSION_CONFLICT".to_owned(),
                message: self.to_string(),
                request_id,
            },
            Self::VersionOverflow
            | Self::InvalidTransition { .. }
            | Self::EditNotAllowedInPendingReview
            | Self::ApprovedRecordImmutable
            | Self::LockedRecordImmutable
            | Self::ApprovedRecordCannotBeDeleted
            | Self::DeleteNotAllowedInPendingReview
            | Self::AdjustmentOnlyForApproved { .. } => nbs_common::AppError::Conflict {
                code: "WORKFLOW_STATE_CONFLICT".to_owned(),
                message: self.to_string(),
                request_id,
            },
        }
    }
}

/// 计算目标状态（纯状态转移表）。
pub const fn next_status(from: DailyStatus, action: ReviewAction) -> Option<DailyStatus> {
    match (from, action) {
        (DailyStatus::Draft, ReviewAction::Submit) => Some(DailyStatus::PendingReview),
        (DailyStatus::Rejected, ReviewAction::Submit) => Some(DailyStatus::PendingReview),
        (DailyStatus::PendingReview, ReviewAction::Withdraw) => Some(DailyStatus::Draft),
        (DailyStatus::PendingReview, ReviewAction::Approve) => Some(DailyStatus::Approved),
        (DailyStatus::PendingReview, ReviewAction::Reject) => Some(DailyStatus::Rejected),
        (DailyStatus::Approved, ReviewAction::Lock) => Some(DailyStatus::Locked),
        (DailyStatus::Locked, ReviewAction::Unlock) => Some(DailyStatus::Approved),
        _ => None,
    }
}

/// 校验并执行一次日报状态迁移。
pub fn apply_transition(req: &TransitionRequest<'_>) -> Result<TransitionOutcome, WorkflowError> {
    ensure_version(req.current_version, req.expected_version)?;

    let to_status =
        next_status(req.current_status, req.action).ok_or(WorkflowError::InvalidTransition {
            from: req.current_status,
            action: req.action,
        })?;

    let trimmed_comment = req
        .review_comment
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);

    match req.action {
        ReviewAction::Approve | ReviewAction::Reject => {
            if req.actor_user_id == req.owner_user_id
                || req.submitted_by_user_id == Some(req.actor_user_id)
            {
                return Err(WorkflowError::SelfReviewNotAllowed);
            }
            if req.action == ReviewAction::Reject && trimmed_comment.is_none() {
                return Err(WorkflowError::RejectReasonRequired);
            }
        }
        ReviewAction::Unlock => {
            if trimmed_comment.is_none() {
                return Err(WorkflowError::UnlockReasonRequired);
            }
        }
        ReviewAction::Submit | ReviewAction::Withdraw | ReviewAction::Lock => {}
    }

    let next_version = req
        .current_version
        .checked_add(1)
        .ok_or(WorkflowError::VersionOverflow)?;

    Ok(TransitionOutcome {
        from_status: req.current_status,
        to_status,
        action: req.action,
        next_version,
        review_comment: trimmed_comment,
        requires_review_log: true,
    })
}

/// 校验乐观锁版本号。
pub const fn ensure_version(
    current_version: u32,
    expected_version: u32,
) -> Result<(), WorkflowError> {
    if current_version != expected_version {
        return Err(WorkflowError::VersionConflict {
            expected: expected_version,
            current: current_version,
        });
    }
    Ok(())
}

/// 校验是否允许普通编辑（`PUT /business/dailies/{id}`）。
///
/// 仅 `DRAFT` 与 `REJECTED` 允许直接编辑，且必须通过乐观锁校验。
pub fn ensure_can_edit(
    status: DailyStatus,
    current_version: u32,
    expected_version: u32,
) -> Result<(), WorkflowError> {
    ensure_version(current_version, expected_version)?;
    match status {
        DailyStatus::Draft | DailyStatus::Rejected => Ok(()),
        DailyStatus::PendingReview => Err(WorkflowError::EditNotAllowedInPendingReview),
        DailyStatus::Approved => Err(WorkflowError::ApprovedRecordImmutable),
        DailyStatus::Locked => Err(WorkflowError::LockedRecordImmutable),
    }
}

/// 校验是否允许物理删除。
///
/// 已审核与已锁定数据严禁物理删除。
pub fn ensure_can_delete_physically(status: DailyStatus) -> Result<(), WorkflowError> {
    match status {
        DailyStatus::Draft | DailyStatus::Rejected => Ok(()),
        DailyStatus::PendingReview => Err(WorkflowError::DeleteNotAllowedInPendingReview),
        DailyStatus::Approved => Err(WorkflowError::ApprovedRecordCannotBeDeleted),
        DailyStatus::Locked => Err(WorkflowError::LockedRecordImmutable),
    }
}

/// 校验是否允许发起更正申请（`ReportAdjustment`）。
pub fn ensure_can_request_adjustment(status: DailyStatus) -> Result<(), WorkflowError> {
    match status {
        DailyStatus::Approved => Ok(()),
        other => Err(WorkflowError::AdjustmentOnlyForApproved { status: other }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn req<'a>(
        status: DailyStatus,
        action: ReviewAction,
        actor: &'a str,
        owner: &'a str,
        submitted_by: Option<&'a str>,
        comment: Option<&'a str>,
    ) -> TransitionRequest<'a> {
        TransitionRequest {
            current_status: status,
            current_version: 1,
            expected_version: 1,
            action,
            actor_user_id: actor,
            owner_user_id: owner,
            submitted_by_user_id: submitted_by,
            review_comment: comment,
        }
    }

    #[test]
    fn valid_lifecycle_transitions_succeed_and_increment_version() {
        let submit = apply_transition(&req(
            DailyStatus::Draft,
            ReviewAction::Submit,
            "emp-1",
            "emp-1",
            None,
            None,
        ))
        .expect("submit");
        assert_eq!(submit.to_status, DailyStatus::PendingReview);
        assert_eq!(submit.next_version, 2);
        assert!(submit.requires_review_log);

        let withdraw = apply_transition(&req(
            DailyStatus::PendingReview,
            ReviewAction::Withdraw,
            "emp-1",
            "emp-1",
            Some("emp-1"),
            Some(" 误点提交 "),
        ))
        .expect("withdraw");
        assert_eq!(withdraw.to_status, DailyStatus::Draft);
        assert_eq!(withdraw.review_comment.as_deref(), Some("误点提交"));

        let approve = apply_transition(&req(
            DailyStatus::PendingReview,
            ReviewAction::Approve,
            "mgr-1",
            "emp-1",
            Some("emp-1"),
            None,
        ))
        .expect("approve");
        assert_eq!(approve.to_status, DailyStatus::Approved);

        let lock = apply_transition(&req(
            DailyStatus::Approved,
            ReviewAction::Lock,
            "fin-1",
            "emp-1",
            Some("emp-1"),
            Some("月结锁定"),
        ))
        .expect("lock");
        assert_eq!(lock.to_status, DailyStatus::Locked);

        let unlock = apply_transition(&req(
            DailyStatus::Locked,
            ReviewAction::Unlock,
            "admin-1",
            "emp-1",
            Some("emp-1"),
            Some("财务申请受控解锁"),
        ))
        .expect("unlock");
        assert_eq!(unlock.to_status, DailyStatus::Approved);

        let resubmit = apply_transition(&req(
            DailyStatus::Rejected,
            ReviewAction::Submit,
            "emp-1",
            "emp-1",
            None,
            None,
        ))
        .expect("resubmit");
        assert_eq!(resubmit.to_status, DailyStatus::PendingReview);
    }

    #[test]
    fn employee_cannot_review_own_report() {
        assert_eq!(
            apply_transition(&req(
                DailyStatus::PendingReview,
                ReviewAction::Approve,
                "emp-1",
                "emp-1",
                Some("emp-2"),
                None,
            )),
            Err(WorkflowError::SelfReviewNotAllowed)
        );
        assert_eq!(
            apply_transition(&req(
                DailyStatus::PendingReview,
                ReviewAction::Reject,
                "emp-2",
                "emp-1",
                Some("emp-2"),
                Some("自己驳回"),
            )),
            Err(WorkflowError::SelfReviewNotAllowed)
        );
    }

    #[test]
    fn reject_and_unlock_require_non_empty_reason() {
        for bad_comment in [None, Some(""), Some("   \t\n  ")] {
            assert_eq!(
                apply_transition(&req(
                    DailyStatus::PendingReview,
                    ReviewAction::Reject,
                    "mgr-1",
                    "emp-1",
                    Some("emp-1"),
                    bad_comment,
                )),
                Err(WorkflowError::RejectReasonRequired)
            );
            assert_eq!(
                apply_transition(&req(
                    DailyStatus::Locked,
                    ReviewAction::Unlock,
                    "admin-1",
                    "emp-1",
                    Some("emp-1"),
                    bad_comment,
                )),
                Err(WorkflowError::UnlockReasonRequired)
            );
        }

        let rejected = apply_transition(&req(
            DailyStatus::PendingReview,
            ReviewAction::Reject,
            "mgr-1",
            "emp-1",
            Some("emp-1"),
            Some("  商品收入与收银导出不一致 "),
        ))
        .expect("reject");
        assert_eq!(rejected.to_status, DailyStatus::Rejected);
        assert_eq!(
            rejected.review_comment.as_deref(),
            Some("商品收入与收银导出不一致")
        );
    }

    #[test]
    fn optimistic_lock_rejects_version_mismatch() {
        let stale = TransitionRequest {
            expected_version: 1,
            current_version: 2,
            ..req(
                DailyStatus::Draft,
                ReviewAction::Submit,
                "emp-1",
                "emp-1",
                None,
                None,
            )
        };
        assert_eq!(
            apply_transition(&stale),
            Err(WorkflowError::VersionConflict {
                expected: 1,
                current: 2
            })
        );
        assert_eq!(
            ensure_can_edit(DailyStatus::Draft, 3, 2),
            Err(WorkflowError::VersionConflict {
                expected: 2,
                current: 3
            })
        );
    }

    #[test]
    fn edit_delete_and_adjustment_guards_match_rules() {
        assert_eq!(ensure_can_edit(DailyStatus::Draft, 1, 1), Ok(()));
        assert_eq!(ensure_can_edit(DailyStatus::Rejected, 1, 1), Ok(()));
        assert_eq!(
            ensure_can_edit(DailyStatus::PendingReview, 1, 1),
            Err(WorkflowError::EditNotAllowedInPendingReview)
        );
        assert_eq!(
            ensure_can_edit(DailyStatus::Approved, 1, 1),
            Err(WorkflowError::ApprovedRecordImmutable)
        );
        assert_eq!(
            ensure_can_edit(DailyStatus::Locked, 1, 1),
            Err(WorkflowError::LockedRecordImmutable)
        );

        assert_eq!(ensure_can_delete_physically(DailyStatus::Draft), Ok(()));
        assert_eq!(ensure_can_delete_physically(DailyStatus::Rejected), Ok(()));
        assert_eq!(
            ensure_can_delete_physically(DailyStatus::PendingReview),
            Err(WorkflowError::DeleteNotAllowedInPendingReview)
        );
        assert_eq!(
            ensure_can_delete_physically(DailyStatus::Approved),
            Err(WorkflowError::ApprovedRecordCannotBeDeleted)
        );
        assert_eq!(
            ensure_can_delete_physically(DailyStatus::Locked),
            Err(WorkflowError::LockedRecordImmutable)
        );

        assert_eq!(ensure_can_request_adjustment(DailyStatus::Approved), Ok(()));
        for other in [
            DailyStatus::Draft,
            DailyStatus::PendingReview,
            DailyStatus::Rejected,
            DailyStatus::Locked,
        ] {
            assert_eq!(
                ensure_can_request_adjustment(other),
                Err(WorkflowError::AdjustmentOnlyForApproved { status: other })
            );
        }
    }

    #[test]
    fn invalid_transitions_are_rejected() {
        for (status, action) in [
            (DailyStatus::Draft, ReviewAction::Approve),
            (DailyStatus::Draft, ReviewAction::Reject),
            (DailyStatus::Draft, ReviewAction::Lock),
            (DailyStatus::PendingReview, ReviewAction::Submit),
            (DailyStatus::PendingReview, ReviewAction::Lock),
            (DailyStatus::Approved, ReviewAction::Approve),
            (DailyStatus::Approved, ReviewAction::Unlock),
            (DailyStatus::Locked, ReviewAction::Reject),
        ] {
            assert_eq!(
                apply_transition(&req(status, action, "mgr-1", "emp-1", None, Some("ok"))),
                Err(WorkflowError::InvalidTransition {
                    from: status,
                    action
                })
            );
        }
    }
}
