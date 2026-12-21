//! nbs-excel Domain 层：纯规则、安全防护、模板列映射、解析校验与字段级冲突检测。
//! 严禁使用 f32/f64 参与金额运算，所有金额均以 rust_decimal::Decimal 处理。

use chrono::{Datelike, Duration, NaiveDate};
use nbs_business::calc::DailyRawInput;
use nbs_common::AppError;
use rust_decimal::{Decimal, RoundingStrategy};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use uuid::Uuid;

pub const DEFAULT_MAX_UPLOAD_MB: u64 = 10;

/// 批次状态常量（对齐数据库 ck_import_batches_status）。
pub mod batch_status {
    pub const UPLOADED: &str = "UPLOADED";
    pub const PARSING: &str = "PARSING";
    pub const VALIDATED: &str = "VALIDATED";
    pub const HAS_ERRORS: &str = "HAS_ERRORS";
    pub const HAS_CONFLICTS: &str = "HAS_CONFLICTS";
    pub const READY_TO_CONFIRM: &str = "READY_TO_CONFIRM";
    pub const CONFIRMED: &str = "CONFIRMED";
    pub const CANCELLED: &str = "CANCELLED";
    pub const FAILED: &str = "FAILED";
}

/// 暂存行状态常量（对齐数据库 ck_import_rows_status）。
pub mod row_status {
    pub const PENDING: &str = "PENDING";
    pub const VALID: &str = "VALID";
    pub const ERROR: &str = "ERROR";
    pub const CONFLICT: &str = "CONFLICT";
    pub const CONFIRMED: &str = "CONFIRMED";
    pub const SKIPPED: &str = "SKIPPED";
}

/// 导入模式（对齐 V1.2 第 8.2 节与数据库 ck_import_batches_mode）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImportMode {
    InsertOnly,
    UpdateNonConflict,
    ReconcileOnly,
}

impl ImportMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InsertOnly => "INSERT_ONLY",
            Self::UpdateNonConflict => "UPDATE_NON_CONFLICT",
            Self::ReconcileOnly => "RECONCILE_ONLY",
        }
    }
}

pub fn parse_import_mode(raw: &str, rid: Option<String>) -> Result<ImportMode, AppError> {
    let normalized = raw.trim().to_ascii_uppercase();
    match normalized.as_str() {
        "" | "INSERT_ONLY" => Ok(ImportMode::InsertOnly),
        "UPDATE_NON_CONFLICT" => Ok(ImportMode::UpdateNonConflict),
        "RECONCILE_ONLY" => Ok(ImportMode::ReconcileOnly),
        other => Err(AppError::BadRequest {
            code: "INVALID_IMPORT_MODE".to_owned(),
            message: format!(
                "不支持的导入模式 '{other}'，仅允许 INSERT_ONLY / UPDATE_NON_CONFLICT / RECONCILE_ONLY"
            ),
            request_id: rid,
        }),
    }
}

/// 冲突处理动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConflictAction {
    KeepExisting,
    UseImport,
    Skip,
}

impl ConflictAction {
    pub fn parse(raw: &str) -> Result<Self, String> {
        match raw.trim().to_ascii_uppercase().as_str() {
            "KEEP_EXISTING" => Ok(Self::KeepExisting),
            "USE_IMPORT" => Ok(Self::UseImport),
            "SKIP" => Ok(Self::Skip),
            other => Err(format!(
                "不支持的冲突处理动作 '{other}'，仅允许 KEEP_EXISTING / USE_IMPORT / SKIP"
            )),
        }
    }
}

/// 导出 CSV/Excel 文本时防公式注入（V1.2 第 8.4 节）。
/// 若首字符为 `=`、`+`、`-`、`@`、`\t`、`\r`，前置单引号 `'`。
pub fn sanitize_excel_text(value: &str) -> String {
    if let Some(first) = value.chars().next()
        && matches!(first, '=' | '+' | '-' | '@' | '\t' | '\r')
    {
        return format!("'{value}");
    }
    value.to_owned()
}

/// 受控存储文件路径（禁止信任用户输入文件名，防止路径穿越）。
pub fn build_controlled_storage_path(upload_dir: &str, batch_id: Uuid) -> PathBuf {
    Path::new(upload_dir).join(format!("{batch_id}.xlsx"))
}

/// 文件安全校验结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileValidationResult {
    pub file_name: String,
    pub size_bytes: usize,
    pub file_hash: String,
}

/// 校验上传文件：防路径穿越、严格仅允许 `.xlsx`、限制大小、计算 SHA-256。
pub fn validate_upload_file(
    file_name: &str,
    bytes: &[u8],
    max_size_mb: u64,
    rid: Option<String>,
) -> Result<FileValidationResult, AppError> {
    let trimmed = file_name.trim();
    if trimmed.is_empty() {
        return Err(AppError::BadRequest {
            code: "INVALID_FILE_NAME".to_owned(),
            message: "文件名不能为空".to_owned(),
            request_id: rid,
        });
    }
    if trimmed.contains('\0')
        || trimmed.contains("..")
        || trimmed.contains('/')
        || trimmed.contains('\\')
    {
        return Err(AppError::BadRequest {
            code: "INVALID_FILE_NAME".to_owned(),
            message: "文件名包含非法路径字符".to_owned(),
            request_id: rid,
        });
    }

    let ext = Path::new(trimmed)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .unwrap_or_default();

    if ext != "xlsx" {
        return Err(AppError::BadRequest {
            code: "UNSUPPORTED_FILE_TYPE".to_owned(),
            message: format!("仅支持 .xlsx 文件，已拒绝 .{ext}"),
            request_id: rid,
        });
    }

    if bytes.is_empty() {
        return Err(AppError::BadRequest {
            code: "EMPTY_FILE".to_owned(),
            message: "上传文件内容为空".to_owned(),
            request_id: rid,
        });
    }

    let effective_max_mb = if max_size_mb == 0 {
        DEFAULT_MAX_UPLOAD_MB
    } else {
        max_size_mb
    };
    let max_bytes = effective_max_mb.saturating_mul(1024 * 1024);
    if (bytes.len() as u64) > max_bytes {
        return Err(AppError::BadRequest {
            code: "FILE_TOO_LARGE".to_owned(),
            message: format!("文件大小超过限制（最大 {effective_max_mb} MB）"),
            request_id: rid,
        });
    }

    let mut hasher = Sha256::new();
    hasher.update(bytes);
    let file_hash = hex::encode(hasher.finalize());

    Ok(FileValidationResult {
        file_name: trimmed.to_owned(),
        size_bytes: bytes.len(),
        file_hash,
    })
}

/// 校验 `.xlsx`（OOXML ZIP 容器）魔数，防范伪装扩展名（如 `.exe` 改名 `.xlsx`）。
pub fn validate_xlsx_signature(bytes: &[u8], rid: Option<String>) -> Result<(), AppError> {
    if bytes.len() < 4 || &bytes[0..4] != b"PK\x03\x04" {
        return Err(AppError::BadRequest {
            code: "INVALID_XLSX_FORMAT".to_owned(),
            message: "文件内容不是有效的 .xlsx 工作簿（ZIP 签名不匹配）".to_owned(),
            request_id: rid,
        });
    }
    Ok(())
}

/// 列数据类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    Date,
    Amount { allow_negative: bool },
    OptionalAmount,
    Integer,
}

/// 模板列定义。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemplateColumn {
    pub key: &'static str,
    pub header: &'static str,
    pub required: bool,
    pub kind: ColumnKind,
}

/// 乐活街店标准模板 23 列（1 个营业日期 + 22 项原始输入）。
/// 中文列名严格对齐 `docs/excel/NBS-010_字段与公式草案_乐活街店.md`。
pub const STANDARD_COLUMNS: &[TemplateColumn] = &[
    TemplateColumn {
        key: "businessDate",
        header: "营业日期",
        required: true,
        kind: ColumnKind::Date,
    },
    TemplateColumn {
        key: "netFeeThirdParty",
        header: "网费收入三方",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "netFeeCash",
        header: "网费收入现金",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: true,
        },
    },
    TemplateColumn {
        key: "meituanAmount",
        header: "美团",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "douyinAmount",
        header: "抖音",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "noodleSausageTissue",
        header: "泡面香肠纸巾",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "snacks",
        header: "零食小吃",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "fridgeDrinks",
        header: "冰箱饮料",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "homemadeGoods",
        header: "自制商品",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "errandCigaretteBetelnut",
        header: "跑腿香烟槟榔",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "riceNoodles",
        header: "盖浇饭面条",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "teaWater",
        header: "清香茶水",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "prizeParkingVoucher",
        header: "中奖兑换停车卷",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "voucherGiftAmount",
        header: "卡券赠送金额",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "thirdPartyTotal",
        header: "三方合计",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "bossReward",
        header: "BOSS奖励",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "rechargeGift",
        header: "充值赠送",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "netFeeConsumption",
        header: "网费消耗",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "onlineCount",
        header: "上机人次",
        required: true,
        kind: ColumnKind::Integer,
    },
    TemplateColumn {
        key: "onlineDuration",
        header: "上机时长",
        required: true,
        kind: ColumnKind::Amount {
            allow_negative: false,
        },
    },
    TemplateColumn {
        key: "drinkCups",
        header: "饮品杯数",
        required: true,
        kind: ColumnKind::Integer,
    },
    TemplateColumn {
        key: "newMembers",
        header: "新会员",
        required: true,
        kind: ColumnKind::Integer,
    },
    TemplateColumn {
        key: "electricityUsage",
        header: "用电量",
        required: false,
        kind: ColumnKind::OptionalAmount,
    },
];

/// 单元格级错误（定位到工作表、行号、列名）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CellError {
    pub sheet: String,
    pub row: i32,
    pub column: String,
    pub message: String,
}

/// 字段级冲突对比（绝不自动覆盖、绝不自动相加）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldConflict {
    pub field: String,
    pub label: String,
    pub existing_value: String,
    pub import_value: String,
}

/// 标准化后的单行导入数据。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NormalizedImportRow {
    pub business_date: String,
    pub input: DailyRawInput,
}

/// 清理表头文字（去除空白、全角空格、换行）。
pub fn normalize_header(raw: &str) -> String {
    raw.replace(['\r', '\n', '\t', '\u{3000}', ' '], "")
        .trim()
        .to_owned()
}

/// 将 Excel 表头行映射到标准列索引。
pub fn map_headers(
    sheet: &str,
    header_row_number: i32,
    headers: &[String],
) -> Result<Vec<(usize, &'static TemplateColumn)>, Vec<CellError>> {
    let mut col_map: Vec<(usize, &'static TemplateColumn)> = Vec::new();
    let mut seen_keys: std::collections::HashSet<&'static str> = std::collections::HashSet::new();
    let mut errors: Vec<CellError> = Vec::new();

    for (idx, raw) in headers.iter().enumerate() {
        let norm = normalize_header(raw);
        if norm.is_empty() {
            continue;
        }
        if let Some(col) = STANDARD_COLUMNS.iter().find(|c| {
            let target = normalize_header(c.header);
            target == norm || target.eq_ignore_ascii_case(&norm)
        }) {
            if seen_keys.insert(col.key) {
                col_map.push((idx, col));
            } else {
                errors.push(CellError {
                    sheet: sheet.to_owned(),
                    row: header_row_number,
                    column: col.header.to_owned(),
                    message: format!("表头列 '{}' 重复出现", col.header),
                });
            }
        }
    }

    for col in STANDARD_COLUMNS {
        if col.required && !seen_keys.contains(col.key) {
            errors.push(CellError {
                sheet: sheet.to_owned(),
                row: header_row_number,
                column: col.header.to_owned(),
                message: format!("缺少必需表头列 '{}'", col.header),
            });
        }
    }

    if errors.is_empty() {
        Ok(col_map)
    } else {
        Err(errors)
    }
}

/// 金额/数值保留 2 位小数规范化（四舍五入 MidpointAwayFromZero）。
pub fn round_2dp(value: Decimal) -> Decimal {
    value.round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
}

/// 将 Excel 日期序列号转换为 NaiveDate（1900 日期系统，基准 1899-12-30）。
pub fn excel_serial_to_date(serial: i64) -> Option<NaiveDate> {
    if !(1..=100_000).contains(&serial) {
        return None;
    }
    let epoch = NaiveDate::from_ymd_opt(1899, 12, 30)?;
    let date = epoch.checked_add_signed(Duration::days(serial))?;
    if date.year() < 1990 || date.year() > 2100 {
        return None;
    }
    Some(date)
}

/// 多格式营业日期解析：支持 `YYYY-MM-DD`、`YYYY/M/D`、`YYYY-M-D`、`YYYY.M.D`、`YYYY年M月D日` 及 Excel 序列号。
pub fn parse_business_date(raw: &str) -> Result<NaiveDate, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("营业日期不能为空".to_owned());
    }
    if trimmed.starts_with('=') {
        return Err("不信任未验证的公式文本作为营业日期".to_owned());
    }

    // 尝试常见文本格式
    for fmt in [
        "%Y-%m-%d",
        "%Y/%m/%d",
        "%Y/%-m/%-d",
        "%Y-%-m-%-d",
        "%Y.%m.%d",
        "%Y.%-m.%-d",
        "%Y年%m月%d日",
        "%Y年%-m月%-d日",
    ] {
        if let Ok(d) = NaiveDate::parse_from_str(trimmed, fmt) {
            return Ok(d);
        }
    }

    // 尝试带时间后缀的 ISO/斜杠日期，例如 "2026-02-01 00:00:00"
    if let Some((date_part, _)) = trimmed.split_once([' ', 'T']) {
        for fmt in ["%Y-%m-%d", "%Y/%m/%d", "%Y/%-m/%-d", "%Y-%-m-%-d"] {
            if let Ok(d) = NaiveDate::parse_from_str(date_part, fmt) {
                return Ok(d);
            }
        }
    }

    // 尝试 Excel 日期序列号（如 "46054" 或 "46054.0"）
    if let Ok(dec) = Decimal::from_str(trimmed) {
        let serial = dec.trunc();
        if let Ok(n) = serial.to_string().parse::<i64>()
            && let Some(d) = excel_serial_to_date(n)
        {
            return Ok(d);
        }
    }

    Err(format!(
        "无法解析营业日期 '{trimmed}'（支持 YYYY-MM-DD、YYYY/M/D 或 Excel 日期序列号）"
    ))
}

/// 严格以 Decimal 解析金额文本（拒绝公式前缀、支持千分位、货币符号、会计红字括号 `(59.00)`）。
pub fn parse_decimal_value(raw: &str, allow_negative: bool) -> Result<Decimal, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(round_2dp(Decimal::ZERO));
    }
    if trimmed.starts_with('=') {
        return Err("不信任未验证的公式文本，请先粘贴为数值".to_owned());
    }

    let (is_paren_negative, inner) = if trimmed.starts_with('(') && trimmed.ends_with(')') {
        (true, &trimmed[1..trimmed.len() - 1])
    } else if trimmed.starts_with('（') && trimmed.ends_with('）') {
        let inner = trimmed
            .strip_prefix('（')
            .and_then(|s| s.strip_suffix('）'))
            .unwrap_or(trimmed);
        (true, inner)
    } else {
        (false, trimmed)
    };

    let cleaned = inner
        .trim()
        .replace([',', '¥', '￥', ' '], "")
        .replace('\u{3000}', "");
    if cleaned.is_empty() {
        return Ok(round_2dp(Decimal::ZERO));
    }

    let mut value =
        Decimal::from_str(&cleaned).map_err(|_| format!("无法解析为有效金额数值: '{trimmed}'"))?;
    if is_paren_negative && value > Decimal::ZERO {
        value = -value;
    }

    let rounded = round_2dp(value);
    if !allow_negative && rounded < Decimal::ZERO {
        return Err(format!("该字段不允许为负数: '{trimmed}'"));
    }

    Ok(rounded)
}

/// 解析非负整数（支持 Excel 浮点字符串如 `"113.0"`）。
pub fn parse_non_negative_int(raw: &str) -> Result<i32, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(0);
    }
    if trimmed.starts_with('=') {
        return Err("不信任未验证的公式文本，请先粘贴为数值".to_owned());
    }
    let cleaned = trimmed.replace([',', ' '], "");
    let dec = Decimal::from_str(&cleaned).map_err(|_| format!("无法解析为整数: '{trimmed}'"))?;
    if !dec.fract().is_zero() {
        return Err(format!("该字段必须为整数，不能包含小数: '{trimmed}'"));
    }
    let int_str = dec.trunc().to_string();
    let val = int_str
        .parse::<i32>()
        .map_err(|_| format!("整数超出范围: '{trimmed}'"))?;
    if val < 0 {
        return Err(format!("该字段不能为负数: '{trimmed}'"));
    }
    Ok(val)
}

/// 从按中文列名组织的原始字符串映射解析单行数据，返回标准化结果与单元格错误列表。
pub fn parse_import_row(
    sheet: &str,
    row_number: i32,
    raw_by_header: &HashMap<String, String>,
) -> (Option<NormalizedImportRow>, Vec<CellError>) {
    let mut errors: Vec<CellError> = Vec::new();
    let get = |header: &str| raw_by_header.get(header).map(String::as_str).unwrap_or("");

    let parsed_date = match parse_business_date(get("营业日期")) {
        Ok(d) => Some(d),
        Err(msg) => {
            errors.push(CellError {
                sheet: sheet.to_owned(),
                row: row_number,
                column: "营业日期".to_owned(),
                message: msg,
            });
            None
        }
    };

    fn parse_amt(
        sheet: &str,
        row_number: i32,
        raw_by_header: &HashMap<String, String>,
        errors: &mut Vec<CellError>,
        header: &str,
        allow_negative: bool,
    ) -> Decimal {
        let raw = raw_by_header.get(header).map(String::as_str).unwrap_or("");
        match parse_decimal_value(raw, allow_negative) {
            Ok(v) => v,
            Err(msg) => {
                errors.push(CellError {
                    sheet: sheet.to_owned(),
                    row: row_number,
                    column: header.to_owned(),
                    message: msg,
                });
                round_2dp(Decimal::ZERO)
            }
        }
    }

    fn parse_int(
        sheet: &str,
        row_number: i32,
        raw_by_header: &HashMap<String, String>,
        errors: &mut Vec<CellError>,
        header: &str,
    ) -> i32 {
        let raw = raw_by_header.get(header).map(String::as_str).unwrap_or("");
        match parse_non_negative_int(raw) {
            Ok(v) => v,
            Err(msg) => {
                errors.push(CellError {
                    sheet: sheet.to_owned(),
                    row: row_number,
                    column: header.to_owned(),
                    message: msg,
                });
                0
            }
        }
    }

    let net_fee_third_party = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "网费收入三方",
        false,
    );
    let net_fee_cash = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "网费收入现金",
        true,
    );
    let meituan_amount = parse_amt(sheet, row_number, raw_by_header, &mut errors, "美团", false);
    let douyin_amount = parse_amt(sheet, row_number, raw_by_header, &mut errors, "抖音", false);
    let noodle_sausage_tissue = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "泡面香肠纸巾",
        false,
    );
    let snacks = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "零食小吃",
        false,
    );
    let fridge_drinks = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "冰箱饮料",
        false,
    );
    let homemade_goods = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "自制商品",
        false,
    );
    let errand_cigarette_betelnut = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "跑腿香烟槟榔",
        false,
    );
    let rice_noodles = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "盖浇饭面条",
        false,
    );
    let tea_water = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "清香茶水",
        false,
    );
    let prize_parking_voucher = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "中奖兑换停车卷",
        false,
    );
    let voucher_gift_amount = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "卡券赠送金额",
        false,
    );
    let third_party_total = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "三方合计",
        false,
    );
    let boss_reward = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "BOSS奖励",
        false,
    );
    let recharge_gift = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "充值赠送",
        false,
    );
    let net_fee_consumption = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "网费消耗",
        false,
    );
    let online_count = parse_int(sheet, row_number, raw_by_header, &mut errors, "上机人次");
    let online_duration = parse_amt(
        sheet,
        row_number,
        raw_by_header,
        &mut errors,
        "上机时长",
        false,
    );
    let drink_cups = parse_int(sheet, row_number, raw_by_header, &mut errors, "饮品杯数");
    let new_members = parse_int(sheet, row_number, raw_by_header, &mut errors, "新会员");

    let elec_raw = get("用电量").trim();
    let electricity_usage = if elec_raw.is_empty() {
        None
    } else {
        match parse_decimal_value(elec_raw, false) {
            Ok(v) => Some(v),
            Err(msg) => {
                errors.push(CellError {
                    sheet: sheet.to_owned(),
                    row: row_number,
                    column: "用电量".to_owned(),
                    message: msg,
                });
                None
            }
        }
    };

    if !errors.is_empty() {
        return (None, errors);
    }

    let business_date = parsed_date
        .expect("date validated when errors empty")
        .format("%Y-%m-%d")
        .to_string();

    let normalized = NormalizedImportRow {
        business_date,
        input: DailyRawInput {
            net_fee_third_party,
            net_fee_cash,
            meituan_amount,
            douyin_amount,
            noodle_sausage_tissue,
            snacks,
            fridge_drinks,
            homemade_goods,
            errand_cigarette_betelnut,
            rice_noodles,
            tea_water,
            prize_parking_voucher,
            voucher_gift_amount,
            third_party_total,
            boss_reward,
            recharge_gift,
            net_fee_consumption,
            online_count,
            online_duration,
            drink_cups,
            new_members,
            electricity_usage,
        },
    };

    (Some(normalized), errors)
}

fn fmt_dec(v: Decimal) -> String {
    format!("{:.2}", round_2dp(v))
}

fn fmt_opt_dec(v: Option<Decimal>) -> String {
    v.map(fmt_dec).unwrap_or_default()
}

/// 字段级冲突检测：比较数据库现有值与 Excel 导入值。
/// 绝不自动覆盖、绝不自动相加。
pub fn detect_conflicts(existing: &DailyRawInput, incoming: &DailyRawInput) -> Vec<FieldConflict> {
    let mut diffs = Vec::new();

    fn cmp_dec(diffs: &mut Vec<FieldConflict>, field: &str, label: &str, a: Decimal, b: Decimal) {
        let ra = round_2dp(a);
        let rb = round_2dp(b);
        if ra != rb {
            diffs.push(FieldConflict {
                field: field.to_owned(),
                label: label.to_owned(),
                existing_value: fmt_dec(ra),
                import_value: fmt_dec(rb),
            });
        }
    }

    fn cmp_int(diffs: &mut Vec<FieldConflict>, field: &str, label: &str, a: i32, b: i32) {
        if a != b {
            diffs.push(FieldConflict {
                field: field.to_owned(),
                label: label.to_owned(),
                existing_value: a.to_string(),
                import_value: b.to_string(),
            });
        }
    }

    cmp_dec(
        &mut diffs,
        "netFeeThirdParty",
        "网费收入三方",
        existing.net_fee_third_party,
        incoming.net_fee_third_party,
    );
    cmp_dec(
        &mut diffs,
        "netFeeCash",
        "网费收入现金",
        existing.net_fee_cash,
        incoming.net_fee_cash,
    );
    cmp_dec(
        &mut diffs,
        "meituanAmount",
        "美团",
        existing.meituan_amount,
        incoming.meituan_amount,
    );
    cmp_dec(
        &mut diffs,
        "douyinAmount",
        "抖音",
        existing.douyin_amount,
        incoming.douyin_amount,
    );
    cmp_dec(
        &mut diffs,
        "noodleSausageTissue",
        "泡面香肠纸巾",
        existing.noodle_sausage_tissue,
        incoming.noodle_sausage_tissue,
    );
    cmp_dec(
        &mut diffs,
        "snacks",
        "零食小吃",
        existing.snacks,
        incoming.snacks,
    );
    cmp_dec(
        &mut diffs,
        "fridgeDrinks",
        "冰箱饮料",
        existing.fridge_drinks,
        incoming.fridge_drinks,
    );
    cmp_dec(
        &mut diffs,
        "homemadeGoods",
        "自制商品",
        existing.homemade_goods,
        incoming.homemade_goods,
    );
    cmp_dec(
        &mut diffs,
        "errandCigaretteBetelnut",
        "跑腿香烟槟榔",
        existing.errand_cigarette_betelnut,
        incoming.errand_cigarette_betelnut,
    );
    cmp_dec(
        &mut diffs,
        "riceNoodles",
        "盖浇饭面条",
        existing.rice_noodles,
        incoming.rice_noodles,
    );
    cmp_dec(
        &mut diffs,
        "teaWater",
        "清香茶水",
        existing.tea_water,
        incoming.tea_water,
    );
    cmp_dec(
        &mut diffs,
        "prizeParkingVoucher",
        "中奖兑换停车卷",
        existing.prize_parking_voucher,
        incoming.prize_parking_voucher,
    );
    cmp_dec(
        &mut diffs,
        "voucherGiftAmount",
        "卡券赠送金额",
        existing.voucher_gift_amount,
        incoming.voucher_gift_amount,
    );
    cmp_dec(
        &mut diffs,
        "thirdPartyTotal",
        "三方合计",
        existing.third_party_total,
        incoming.third_party_total,
    );
    cmp_dec(
        &mut diffs,
        "bossReward",
        "BOSS奖励",
        existing.boss_reward,
        incoming.boss_reward,
    );
    cmp_dec(
        &mut diffs,
        "rechargeGift",
        "充值赠送",
        existing.recharge_gift,
        incoming.recharge_gift,
    );
    cmp_dec(
        &mut diffs,
        "netFeeConsumption",
        "网费消耗",
        existing.net_fee_consumption,
        incoming.net_fee_consumption,
    );
    cmp_int(
        &mut diffs,
        "onlineCount",
        "上机人次",
        existing.online_count,
        incoming.online_count,
    );
    cmp_dec(
        &mut diffs,
        "onlineDuration",
        "上机时长",
        existing.online_duration,
        incoming.online_duration,
    );
    cmp_int(
        &mut diffs,
        "drinkCups",
        "饮品杯数",
        existing.drink_cups,
        incoming.drink_cups,
    );
    cmp_int(
        &mut diffs,
        "newMembers",
        "新会员",
        existing.new_members,
        incoming.new_members,
    );

    let elec_eq = match (existing.electricity_usage, incoming.electricity_usage) {
        (None, None) => true,
        (Some(a), Some(b)) => round_2dp(a) == round_2dp(b),
        _ => false,
    };
    if !elec_eq {
        diffs.push(FieldConflict {
            field: "electricityUsage".to_owned(),
            label: "用电量".to_owned(),
            existing_value: fmt_opt_dec(existing.electricity_usage),
            import_value: fmt_opt_dec(incoming.electricity_usage),
        });
    }

    diffs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).expect("valid decimal")
    }

    fn base_raw() -> DailyRawInput {
        DailyRawInput {
            net_fee_third_party: d("1818.00"),
            net_fee_cash: d("630.00"),
            meituan_amount: d("434.22"),
            douyin_amount: d("129.55"),
            noodle_sausage_tissue: d("244.50"),
            snacks: d("171.00"),
            fridge_drinks: d("416.00"),
            homemade_goods: d("8.00"),
            errand_cigarette_betelnut: d("350.00"),
            rice_noodles: d("0.00"),
            tea_water: d("194.00"),
            prize_parking_voucher: d("5.00"),
            voucher_gift_amount: d("8.00"),
            third_party_total: d("3186.00"),
            boss_reward: d("0.00"),
            recharge_gift: d("3879.94"),
            net_fee_consumption: d("5625.00"),
            online_count: 113,
            online_duration: d("544.35"),
            drink_cups: 1,
            new_members: 20,
            electricity_usage: None,
        }
    }

    #[test]
    fn sanitize_excel_text_prevents_formula_injection() {
        assert_eq!(sanitize_excel_text("=SUM(A1:A10)"), "'=SUM(A1:A10)");
        assert_eq!(
            sanitize_excel_text("+cmd|' /C calc'!A0"),
            "'+cmd|' /C calc'!A0"
        );
        assert_eq!(sanitize_excel_text("-1+1"), "'-1+1");
        assert_eq!(sanitize_excel_text("@SUM(1,2)"), "'@SUM(1,2)");
        assert_eq!(sanitize_excel_text("\t=1+1"), "'\t=1+1");
        assert_eq!(sanitize_excel_text("\r=1+1"), "'\r=1+1");
        assert_eq!(sanitize_excel_text("正常备注文本"), "正常备注文本");
        assert_eq!(sanitize_excel_text(""), "");
    }

    #[test]
    fn validate_upload_file_enforces_extension_size_and_path_safety() {
        let valid = validate_upload_file("2026-02日报.xlsx", b"sample-content", 10, None)
            .expect("xlsx should pass");
        assert_eq!(valid.file_name, "2026-02日报.xlsx");
        assert_eq!(valid.size_bytes, 14);
        assert_eq!(valid.file_hash.len(), 64);

        // 拒绝 .xlsm / .xls / .exe
        assert!(validate_upload_file("report.xlsm", b"abc", 10, None).is_err());
        assert!(validate_upload_file("report.xls", b"abc", 10, None).is_err());
        assert!(validate_upload_file("evil.exe", b"abc", 10, None).is_err());
        // 拒绝路径穿越
        assert!(validate_upload_file("../secret.xlsx", b"abc", 10, None).is_err());
        assert!(validate_upload_file("dir/file.xlsx", b"abc", 10, None).is_err());
        // 拒绝超大小
        let oversized = vec![0u8; 2 * 1024 * 1024];
        assert!(validate_upload_file("big.xlsx", &oversized, 1, None).is_err());
        // 拒绝空文件
        assert!(validate_upload_file("empty.xlsx", b"", 10, None).is_err());
    }

    #[test]
    fn maps_chinese_headers_and_parses_negative_cash() {
        let headers: Vec<String> = STANDARD_COLUMNS
            .iter()
            .filter(|c| c.key != "electricityUsage") // 用电量可选
            .map(|c| c.header.to_owned())
            .collect();
        let mapping =
            map_headers("Sheet1", 1, &headers).expect("headers without optional col valid");
        assert_eq!(mapping.len(), 22);

        let mut raw = HashMap::new();
        raw.insert("营业日期".to_owned(), "2026-02-18".to_owned());
        raw.insert("网费收入三方".to_owned(), "3,350.00".to_owned());
        raw.insert("网费收入现金".to_owned(), "(59.00)".to_owned());
        raw.insert("美团".to_owned(), "802.13".to_owned());
        raw.insert("抖音".to_owned(), "314.15".to_owned());
        raw.insert("泡面香肠纸巾".to_owned(), "74.5".to_owned());
        raw.insert("零食小吃".to_owned(), "154.50".to_owned());
        raw.insert("冰箱饮料".to_owned(), "587".to_owned());
        raw.insert("自制商品".to_owned(), "8.00".to_owned());
        raw.insert("跑腿香烟槟榔".to_owned(), "322.00".to_owned());
        raw.insert("盖浇饭面条".to_owned(), "246.00".to_owned());
        raw.insert("清香茶水".to_owned(), "180.00".to_owned());
        raw.insert("中奖兑换停车卷".to_owned(), "65.20".to_owned());
        raw.insert("卡券赠送金额".to_owned(), "199.00".to_owned());
        raw.insert("三方合计".to_owned(), "4920.70".to_owned());
        raw.insert("BOSS奖励".to_owned(), "".to_owned());
        raw.insert("充值赠送".to_owned(), "6460.98".to_owned());
        raw.insert("网费消耗".to_owned(), "10079.32".to_owned());
        raw.insert("上机人次".to_owned(), "217.0".to_owned());
        raw.insert("上机时长".to_owned(), "972.38".to_owned());
        raw.insert("饮品杯数".to_owned(), "1".to_owned());
        raw.insert("新会员".to_owned(), "30".to_owned());

        let (norm, errs) = parse_import_row("Sheet1", 2, &raw);
        assert!(errs.is_empty(), "unexpected errors: {errs:?}");
        let norm = norm.expect("normalized row");
        assert_eq!(norm.business_date, "2026-02-18");
        assert_eq!(norm.input.net_fee_cash, d("-59.00"));
        assert_eq!(norm.input.net_fee_third_party, d("3350.00"));
        assert_eq!(norm.input.boss_reward, d("0.00"));
        assert_eq!(norm.input.online_count, 217);
        assert_eq!(norm.input.electricity_usage, None);

        // 也支持直接负号
        raw.insert("网费收入现金".to_owned(), "-59.00".to_owned());
        let (norm2, errs2) = parse_import_row("Sheet1", 3, &raw);
        assert!(errs2.is_empty());
        assert_eq!(norm2.unwrap().input.net_fee_cash, d("-59.00"));

        // 公式前缀应被拦截
        raw.insert("美团".to_owned(), "=100+200".to_owned());
        let (norm3, errs3) = parse_import_row("Sheet1", 4, &raw);
        assert!(norm3.is_none());
        assert_eq!(errs3.len(), 1);
        assert_eq!(errs3[0].column, "美团");
    }

    #[test]
    fn detect_conflicts_reports_exact_field_diffs() {
        let existing = base_raw();
        let mut incoming = base_raw();
        // 等价数值（精度不同）不应产生冲突
        incoming.net_fee_third_party = d("1818");
        assert!(detect_conflicts(&existing, &incoming).is_empty());

        incoming.net_fee_cash = d("520.00");
        incoming.electricity_usage = Some(d("350.50"));
        let diffs = detect_conflicts(&existing, &incoming);
        assert_eq!(diffs.len(), 2);
        assert_eq!(diffs[0].field, "netFeeCash");
        assert_eq!(diffs[0].label, "网费收入现金");
        assert_eq!(diffs[0].existing_value, "630.00");
        assert_eq!(diffs[0].import_value, "520.00");
        assert_eq!(diffs[1].field, "electricityUsage");
        assert_eq!(diffs[1].existing_value, "");
        assert_eq!(diffs[1].import_value, "350.50");
    }

    #[test]
    fn parses_iso_slash_and_excel_serial_dates() {
        let expected = NaiveDate::from_ymd_opt(2026, 2, 1).unwrap();
        assert_eq!(parse_business_date("2026-02-01").unwrap(), expected);
        assert_eq!(parse_business_date("2026/2/1").unwrap(), expected);
        assert_eq!(parse_business_date("2026/02/01").unwrap(), expected);
        assert_eq!(
            parse_business_date("2026-02-01 00:00:00").unwrap(),
            expected
        );
        assert_eq!(parse_business_date("2026年2月1日").unwrap(), expected);
        // 2026-02-01 的 Excel 1900 序列号为 46054
        assert_eq!(excel_serial_to_date(46054), Some(expected));
        assert_eq!(parse_business_date("46054").unwrap(), expected);
        assert_eq!(parse_business_date("46054.0").unwrap(), expected);
        assert!(parse_business_date("not-a-date").is_err());
        assert!(parse_business_date("=TODAY()").is_err());
    }
}
