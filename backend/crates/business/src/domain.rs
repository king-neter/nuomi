use std::fmt;

use rust_decimal::Decimal;

use crate::calc::DailyRawInput;

/// 金额字段上限（对应数据库 `NUMERIC(14,2)`：整数部分最多 12 位）。
fn money_abs_limit() -> Decimal {
    Decimal::new(1_000_000_000_000, 0)
}

/// 时长/电量字段上限（对应数据库 `NUMERIC(12,2)`：整数部分最多 10 位）。
fn precise_abs_limit() -> Decimal {
    Decimal::new(10_000_000_000, 0)
}

/// 校验单个十进制字段：最多 2 位小数、绝对值不超上限、必要时非负。
fn ensure_decimal_field(
    label: &str,
    value: Decimal,
    allow_negative: bool,
    abs_limit: Decimal,
) -> Result<(), String> {
    if value.scale() > 2 {
        return Err(format!("「{label}」最多保留 2 位小数"));
    }
    if value.abs() >= abs_limit {
        return Err(format!(
            "「{label}」数值超出有效范围（绝对值须小于 {abs_limit}）"
        ));
    }
    if !allow_negative && value.is_sign_negative() {
        return Err(format!("「{label}」不能为负数"));
    }
    Ok(())
}

/// 校验单个整数字段：非负。
fn ensure_int_field(label: &str, value: i32) -> Result<(), String> {
    if value < 0 {
        return Err(format!("「{label}」不能为负数"));
    }
    Ok(())
}

/// 校验营业日报 25 项原始录入数据（与前端 / 数据库 CHECK 约束保持同一套规则）。
///
/// 规则：
/// - 「网费收入现金」与「商品卡券抵扣」允许负数/零/正数，其余 18 个金额字段必须非负；
/// - 金额最多 2 位小数，绝对值须小于 10^12（`NUMERIC(14,2)`）；
/// - 上机时长与用电量绝对值须小于 10^10（`NUMERIC(12,2)`）；
/// - 上机人次、饮品杯数、新增会员必须为非负整数；
/// - 用电量允许为空（未抄表）。
pub fn validate_raw_input(input: &DailyRawInput) -> Result<(), BusinessDomainError> {
    let money_fields: [(&str, Decimal, bool); 20] = [
        ("网费收入三方", input.net_fee_third_party, false),
        ("网费收入现金", input.net_fee_cash, true),
        ("美团", input.meituan_amount, false),
        ("抖音", input.douyin_amount, false),
        ("泡面香肠纸巾", input.noodle_sausage_tissue, false),
        ("零食小吃", input.snacks, false),
        ("冰箱饮料", input.fridge_drinks, false),
        ("自制商品", input.homemade_goods, false),
        ("炸食盖浇饭", input.fried_rice_bowls, false),
        ("雪糕", input.ice_cream, false),
        ("跑腿香烟代购", input.errand_cigarette_betelnut, false),
        ("水吧（含茶叶）", input.water_bar_tea, false),
        ("商品兑奖", input.goods_prize, false),
        ("商品卡券抵扣", input.goods_voucher_deduction, true),
        ("自选外设", input.custom_peripherals, false),
        ("卡券赠送金额", input.voucher_gift_amount, false),
        ("三方合计", input.third_party_total, false),
        ("BOSS奖励", input.boss_reward, false),
        ("充值赠送", input.recharge_gift, false),
        ("网费消耗", input.net_fee_consumption, false),
    ];
    for (label, value, allow_negative) in money_fields {
        if let Err(reason) = ensure_decimal_field(label, value, allow_negative, money_abs_limit()) {
            return Err(BusinessDomainError::InvalidDailyInput(reason));
        }
    }

    if let Err(reason) = ensure_decimal_field(
        "上机时长",
        input.online_duration,
        false,
        precise_abs_limit(),
    ) {
        return Err(BusinessDomainError::InvalidDailyInput(reason));
    }
    if let Some(electricity) = input.electricity_usage
        && let Err(reason) = ensure_decimal_field("用电量", electricity, false, precise_abs_limit())
    {
        return Err(BusinessDomainError::InvalidDailyInput(reason));
    }

    for (label, value) in [
        ("上机人次", input.online_count),
        ("饮品杯数", input.drink_cups),
        ("新增会员", input.new_members),
    ] {
        if let Err(reason) = ensure_int_field(label, value) {
            return Err(BusinessDomainError::InvalidDailyInput(reason));
        }
    }

    Ok(())
}

/// 经营明细数据来源类型（对应 `daily_revenue_items.source_type`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DailySourceType {
    MiniProgram,
    AdminWeb,
    SystemCalculation,
}

impl DailySourceType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::MiniProgram => "MINI_PROGRAM",
            Self::AdminWeb => "ADMIN_WEB",
            Self::SystemCalculation => "SYSTEM_CALCULATION",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, BusinessDomainError> {
        match raw {
            "MINI_PROGRAM" => Ok(Self::MiniProgram),
            "ADMIN_WEB" => Ok(Self::AdminWeb),
            "SYSTEM_CALCULATION" => Ok(Self::SystemCalculation),
            other => Err(BusinessDomainError::InvalidSourceType(other.to_owned())),
        }
    }
}

/// 营业日报状态（与 `workflow` 中 `business_daily.status` 保持一致）。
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
    InvalidDailyInput(String),
}

impl fmt::Display for BusinessDomainError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourceType(s) => write!(f, "非法数据来源类型: {s}"),
            Self::EmptyStoreId => write!(f, "门店 ID 不能为空"),
            Self::InvalidBusinessDate(d) => write!(f, "非法营业日期格式（应为 YYYY-MM-DD）: {d}"),
            Self::InvalidDailyInput(reason) => write!(f, "日报录入数据校验失败：{reason}"),
        }
    }
}

impl std::error::Error for BusinessDomainError {}

impl BusinessDomainError {
    /// 转换为统一 API 错误响应。
    pub fn to_app_error(&self, request_id: Option<String>) -> common::AppError {
        let code = match self {
            Self::InvalidDailyInput(_) => "DAILY_INPUT_INVALID",
            _ => "BUSINESS_INVALID_PARAMETER",
        };
        common::AppError::BadRequest {
            code: code.to_owned(),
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
    use std::str::FromStr;

    #[test]
    fn source_type_round_trip() {
        for source in [
            DailySourceType::MiniProgram,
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

    fn raw_input_fixture() -> DailyRawInput {
        let money = |s: &str| Decimal::from_str(s).expect("valid decimal");
        DailyRawInput {
            net_fee_third_party: money("100.00"),
            net_fee_cash: money("-10.00"),
            meituan_amount: money("50.00"),
            douyin_amount: money("20.00"),
            noodle_sausage_tissue: money("1.50"),
            snacks: money("2.50"),
            fridge_drinks: money("3.50"),
            homemade_goods: money("4.50"),
            fried_rice_bowls: money("6.50"),
            ice_cream: money("1.50"),
            errand_cigarette_betelnut: money("5.50"),
            water_bar_tea: money("7.50"),
            goods_prize: money("8.50"),
            goods_voucher_deduction: money("-12.50"),
            custom_peripherals: money("3.50"),
            voucher_gift_amount: money("9.50"),
            third_party_total: money("10.50"),
            boss_reward: money("11.50"),
            recharge_gift: money("12.50"),
            net_fee_consumption: money("13.50"),
            online_count: 55,
            online_duration: money("20.5"),
            drink_cups: 30,
            new_members: 2,
            electricity_usage: Some(money("180.25")),
        }
    }

    #[test]
    fn validate_raw_input_accepts_normal_input_with_negative_cash() {
        assert!(validate_raw_input(&raw_input_fixture()).is_ok());
    }

    #[test]
    fn validate_raw_input_rejects_negative_on_non_negative_fields() {
        let mut input = raw_input_fixture();
        input.meituan_amount = Decimal::from_str("-1.00").expect("valid decimal");
        let err = validate_raw_input(&input).expect_err("should reject negative meituan");
        assert_eq!(
            err,
            BusinessDomainError::InvalidDailyInput("「美团」不能为负数".to_owned())
        );

        let mut input = raw_input_fixture();
        input.electricity_usage = Some(Decimal::from_str("-0.01").expect("valid decimal"));
        assert!(matches!(
            validate_raw_input(&input),
            Err(BusinessDomainError::InvalidDailyInput(_))
        ));
    }

    #[test]
    fn validate_raw_input_rejects_extra_decimal_places() {
        let mut input = raw_input_fixture();
        input.snacks = Decimal::from_str("1.234").expect("valid decimal");
        assert!(matches!(
            validate_raw_input(&input),
            Err(BusinessDomainError::InvalidDailyInput(_))
        ));
    }

    #[test]
    fn validate_raw_input_rejects_out_of_range_values() {
        let mut input = raw_input_fixture();
        input.boss_reward = Decimal::from_str("1000000000000.00").expect("valid decimal");
        assert!(matches!(
            validate_raw_input(&input),
            Err(BusinessDomainError::InvalidDailyInput(_))
        ));

        let mut input = raw_input_fixture();
        input.boss_reward = Decimal::from_str("999999999999.99").expect("valid decimal");
        assert!(validate_raw_input(&input).is_ok());

        let mut input = raw_input_fixture();
        input.online_duration = Decimal::from_str("10000000000.00").expect("valid decimal");
        assert!(matches!(
            validate_raw_input(&input),
            Err(BusinessDomainError::InvalidDailyInput(_))
        ));
    }

    #[test]
    fn validate_raw_input_rejects_negative_integers_and_accepts_missing_electricity() {
        let mut input = raw_input_fixture();
        input.online_count = -1;
        assert!(matches!(
            validate_raw_input(&input),
            Err(BusinessDomainError::InvalidDailyInput(_))
        ));

        let mut input = raw_input_fixture();
        input.electricity_usage = None;
        assert!(validate_raw_input(&input).is_ok());
    }
}
