//! NBS 营业经营数据领域基础模型（NBS-011，设计基线 V1.2 第 4.6、5.1、9、15.2 节）。
//!
//! **重要约束（TODO(NBS-010)）：**
//! 在取得原始营业 Excel 及计费/收银系统真实导出样本前，本模块**不实现、不猜测**
//! 任何财务计算公式、收入分类字典或扩展经营指标口径。

use std::fmt;

/// 经营明细数据来源类型（对应 `daily_revenue_items.source_type`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DailySourceType {
    MiniProgram,
    ExcelImport,
    AdminWeb,
    SystemCalculation,
}

impl DailySourceType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MiniProgram => "MINI_PROGRAM",
            Self::ExcelImport => "EXCEL_IMPORT",
            Self::AdminWeb => "ADMIN_WEB",
            Self::SystemCalculation => "SYSTEM_CALCULATION",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, BusinessDomainError> {
        match raw {
            "MINI_PROGRAM" => Ok(Self::MiniProgram),
            "EXCEL_IMPORT" => Ok(Self::ExcelImport),
            "ADMIN_WEB" => Ok(Self::AdminWeb),
            "SYSTEM_CALCULATION" => Ok(Self::SystemCalculation),
            other => Err(BusinessDomainError::InvalidSourceType(other.to_owned())),
        }
    }
}

/// 营业日报状态（与 `nbs-workflow` 中 `business_daily.status` 保持一致）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DailyRecordStatus {
    Draft,
    PendingReview,
    Rejected,
    Approved,
    Locked,
}

impl DailyRecordStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "DRAFT",
            Self::PendingReview => "PENDING_REVIEW",
            Self::Rejected => "REJECTED",
            Self::Approved => "APPROVED",
            Self::Locked => "LOCKED",
        }
    }
}

/// 历史导入记录核验状态（未核实历史数据一律不得进入正式报表）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HistoricalVerificationStatus {
    /// 非历史迁入记录（常规业务录入/对账记录）。
    NotHistorical,
    /// 历史迁入待核验。
    PendingVerification,
    /// 业务方已明确核验通过。
    Verified,
    /// 历史核验未通过。
    Rejected,
}

impl HistoricalVerificationStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NotHistorical => "NOT_HISTORICAL",
            Self::PendingVerification => "PENDING_VERIFICATION",
            Self::Verified => "VERIFIED",
            Self::Rejected => "REJECTED",
        }
    }
}

/// 正式经营报表入账资格判定输入。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportInclusionInput {
    pub status: DailyRecordStatus,
    pub historical_verification: HistoricalVerificationStatus,
}

/// 排除出正式经营报表的原因。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportExclusionReason {
    /// 状态不是 `APPROVED` 或 `LOCKED`。
    NotApprovedStatus(DailyRecordStatus),
    /// 历史数据尚未核验通过。
    HistoricalUnverified,
    /// 历史数据核验未通过。
    HistoricalRejected,
}

/// 正式经营报表入账资格判定结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportInclusionDecision {
    Included,
    Excluded(ReportExclusionReason),
}

/// 门店日报唯一业务键（对应数据库约束 `UNIQUE(store_id, business_date)`）。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StoreDailyKey {
    pub store_id: String,
    /// 营业日期（`YYYY-MM-DD`，对应数据库 `DATE`）。
    pub business_date: String,
}

impl StoreDailyKey {
    pub fn new(
        store_id: impl Into<String>,
        business_date: impl Into<String>,
    ) -> Result<Self, BusinessDomainError> {
        let store_id = store_id.into();
        let business_date = business_date.into();
        if store_id.trim().is_empty() {
            return Err(BusinessDomainError::EmptyStoreId);
        }
        if !is_valid_iso_date(&business_date) {
            return Err(BusinessDomainError::InvalidBusinessDate(business_date));
        }
        Ok(Self {
            store_id,
            business_date,
        })
    }
}

/// 营业领域错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BusinessDomainError {
    InvalidSourceType(String),
    EmptyStoreId,
    InvalidBusinessDate(String),
}

impl fmt::Display for BusinessDomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourceType(s) => write!(f, "非法数据来源类型: {s}"),
            Self::EmptyStoreId => write!(f, "门店 ID 不能为空"),
            Self::InvalidBusinessDate(d) => write!(f, "非法营业日期格式（应为 YYYY-MM-DD）: {d}"),
        }
    }
}

impl std::error::Error for BusinessDomainError {}

impl BusinessDomainError {
    /// 转换为统一 API 错误响应。
    pub fn to_app_error(&self, request_id: Option<String>) -> nbs_common::AppError {
        nbs_common::AppError::BadRequest {
            code: "BUSINESS_INVALID_PARAMETER".to_owned(),
            message: self.to_string(),
            request_id,
        }
    }
}

/// 判定日报记录是否具备进入正式经营报表的资格。
///
/// 规则（第 5.1、15.2 节）：
/// - `PENDING_VERIFICATION` / `REJECTED` 历史记录一律排除；
/// - `DRAFT` / `PENDING_REVIEW` / `REJECTED` 状态一律排除；
/// - 仅 `APPROVED` / `LOCKED` 且非未核实/被拒历史记录允许入账。
pub const fn evaluate_report_inclusion(input: ReportInclusionInput) -> ReportInclusionDecision {
    match input.historical_verification {
        HistoricalVerificationStatus::PendingVerification => {
            return ReportInclusionDecision::Excluded(ReportExclusionReason::HistoricalUnverified);
        }
        HistoricalVerificationStatus::Rejected => {
            return ReportInclusionDecision::Excluded(ReportExclusionReason::HistoricalRejected);
        }
        HistoricalVerificationStatus::NotHistorical | HistoricalVerificationStatus::Verified => {}
    }

    match input.status {
        DailyRecordStatus::Approved | DailyRecordStatus::Locked => {
            ReportInclusionDecision::Included
        }
        other => ReportInclusionDecision::Excluded(ReportExclusionReason::NotApprovedStatus(other)),
    }
}

/// 便捷布尔判定：是否允许汇总进入正式经营报表。
pub const fn is_eligible_for_formal_report(input: ReportInclusionInput) -> bool {
    matches!(
        evaluate_report_inclusion(input),
        ReportInclusionDecision::Included
    )
}

fn is_valid_iso_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let is_digits = |slice: &[u8]| slice.iter().all(|b| b.is_ascii_digit());
    if !is_digits(&bytes[0..4]) || !is_digits(&bytes[5..7]) || !is_digits(&bytes[8..10]) {
        return false;
    }
    let year: u32 = value[0..4].parse().unwrap_or(0);
    let month: u32 = value[5..7].parse().unwrap_or(0);
    let day: u32 = value[8..10].parse().unwrap_or(0);
    if year == 0 || !(1..=12).contains(&month) || day == 0 {
        return false;
    }
    let is_leap = (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => return false,
    };
    day <= max_day
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_type_round_trip() {
        for source in [
            DailySourceType::MiniProgram,
            DailySourceType::ExcelImport,
            DailySourceType::AdminWeb,
            DailySourceType::SystemCalculation,
        ] {
            assert_eq!(DailySourceType::parse(source.as_str()), Ok(source));
        }
        assert!(DailySourceType::parse("MANUAL_GUESS").is_err());
    }

    #[test]
    fn report_inclusion_matrix_excludes_unapproved_and_unverified_records() {
        let statuses = [
            DailyRecordStatus::Draft,
            DailyRecordStatus::PendingReview,
            DailyRecordStatus::Rejected,
            DailyRecordStatus::Approved,
            DailyRecordStatus::Locked,
        ];
        let verifications = [
            HistoricalVerificationStatus::NotHistorical,
            HistoricalVerificationStatus::PendingVerification,
            HistoricalVerificationStatus::Verified,
            HistoricalVerificationStatus::Rejected,
        ];

        for status in statuses {
            for verification in verifications {
                let input = ReportInclusionInput {
                    status,
                    historical_verification: verification,
                };
                let expected = matches!(
                    status,
                    DailyRecordStatus::Approved | DailyRecordStatus::Locked
                ) && matches!(
                    verification,
                    HistoricalVerificationStatus::NotHistorical
                        | HistoricalVerificationStatus::Verified
                );
                assert_eq!(
                    is_eligible_for_formal_report(input),
                    expected,
                    "status={status:?}, verification={verification:?}"
                );
            }
        }
    }

    #[test]
    fn report_exclusion_returns_specific_reason() {
        assert_eq!(
            evaluate_report_inclusion(ReportInclusionInput {
                status: DailyRecordStatus::Approved,
                historical_verification: HistoricalVerificationStatus::PendingVerification,
            }),
            ReportInclusionDecision::Excluded(ReportExclusionReason::HistoricalUnverified)
        );
        assert_eq!(
            evaluate_report_inclusion(ReportInclusionInput {
                status: DailyRecordStatus::Locked,
                historical_verification: HistoricalVerificationStatus::Rejected,
            }),
            ReportInclusionDecision::Excluded(ReportExclusionReason::HistoricalRejected)
        );
        assert_eq!(
            evaluate_report_inclusion(ReportInclusionInput {
                status: DailyRecordStatus::PendingReview,
                historical_verification: HistoricalVerificationStatus::NotHistorical,
            }),
            ReportInclusionDecision::Excluded(ReportExclusionReason::NotApprovedStatus(
                DailyRecordStatus::PendingReview
            ))
        );
    }

    #[test]
    fn store_daily_key_validates_business_date() {
        assert!(StoreDailyKey::new("store-1", "2026-12-19").is_ok());
        assert!(StoreDailyKey::new("store-1", "2024-02-29").is_ok());
        assert!(StoreDailyKey::new("", "2026-12-19").is_err());
        assert!(StoreDailyKey::new("store-1", "2026-02-29").is_err());
        assert!(StoreDailyKey::new("store-1", "2026-13-01").is_err());
        assert!(StoreDailyKey::new("store-1", "2026/12/19").is_err());
    }
}
