//! 营业日报 Excel（`.xlsx`）导出构建器（对齐合肥高铁西站店新模板口径）。
//! 包含：基础信息（8 列）+ 原始录入（25 项）+ 后端 Decimal 计算指标（15 项）+ 备注（1 列）+ 底部合计/均值行。

use business::application::DailyRecordDto;
use chrono::{Duration, Utc};
use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
use rust_decimal::prelude::ToPrimitive;
use rust_xlsxwriter::{Color, Format, FormatAlign, FormatBorder, Workbook, XlsxError};

const HEADER_ROW: u32 = 1;
const DATA_START_ROW: u32 = 2;

const COLUMNS: &[(&str, f64)] = &[
    // 基础信息（8）
    ("营业日期", 13.0),
    ("门店", 24.0),
    ("机位数", 8.0),
    ("状态", 10.0),
    ("来源", 12.0),
    ("创建人", 12.0),
    ("审核人", 12.0),
    ("审核时间", 19.0),
    // 网费收入（原始 4 + 计算 3）
    ("网费收入三方", 14.0),
    ("网费收入现金", 14.0),
    ("网费线下收入", 14.0),
    ("美团", 13.0),
    ("抖音", 13.0),
    ("线上团购总额", 14.0),
    ("网费总收入", 14.0),
    // 商品收入（原始 11 + 计算 2）
    ("泡面香肠纸巾", 15.0),
    ("零食小吃", 12.0),
    ("冰箱饮料", 12.0),
    ("自制商品", 12.0),
    ("炸食盖浇饭", 13.0),
    ("雪糕", 10.0),
    ("跑腿香烟代购", 14.0),
    ("水吧（含茶叶）", 15.0),
    ("商品兑奖", 12.0),
    ("商品卡券抵扣", 14.0),
    ("普通商品总额", 14.0),
    ("自选外设", 12.0),
    ("商品总收入", 14.0),
    // 汇总与对账（原始 5 + 计算 3）
    ("营业总收入", 15.0),
    ("卡券赠送金额", 14.0),
    ("三方合计", 13.0),
    ("现金应存", 13.0),
    ("BOSS奖励", 12.0),
    ("充值赠送", 13.0),
    ("网费总额", 14.0),
    ("网费消耗", 13.0),
    // 上机与效率（原始 5 + 计算 7）
    ("上机人次", 10.0),
    ("上机时长(小时)", 15.0),
    ("饮品杯数", 10.0),
    ("点单率", 10.0),
    ("人均时长(小时)", 15.0),
    ("客单价", 11.0),
    ("上座率", 10.0),
    ("机效(元/台/天)", 15.0),
    ("新会员", 10.0),
    ("用电量(度)", 13.0),
    ("日单机用电(度/台/天)", 20.0),
    ("单位时长用电(度/时)", 19.0),
    // 备注（1）
    ("备注", 28.0),
];

pub fn status_label(status: &str) -> &'static str {
    match status {
        "DRAFT" => "草稿",
        "PENDING_REVIEW" => "待审核",
        "APPROVED" => "已通过",
        "REJECTED" => "已驳回",
        "LOCKED" => "已锁定",
        _ => "未知",
    }
}

fn source_label(source_type: &str) -> &'static str {
    match source_type {
        "ADMIN_WEB" => "管理后台",
        "MINI_PROGRAM" => "微信小程序",
        "SYSTEM_CALCULATION" => "系统计算",
        _ => "-",
    }
}

fn to_f64(value: Decimal) -> f64 {
    value.to_f64().unwrap_or(0.0)
}

fn safe_ratio(numerator: Decimal, denominator: Decimal, scale: u32) -> Decimal {
    if denominator.is_zero() {
        return Decimal::ZERO;
    }
    (numerator / denominator).round_dp_with_strategy(scale, RoundingStrategy::MidpointAwayFromZero)
}

pub fn build_export_filename(month: Option<&str>, status: Option<&str>) -> (String, String) {
    let month_part = month
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("all");
    let status_part_ascii = status
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("_{}", s.to_ascii_lowercase()))
        .unwrap_or_default();
    let status_part_cn = status
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("_{}", status_label(s)))
        .unwrap_or_default();

    let ascii_name = format!("daily-reports_{month_part}{status_part_ascii}.xlsx");
    let cn_name = format!("营业日报_{month_part}{status_part_cn}.xlsx");
    (ascii_name, cn_name)
}

pub fn build_dailies_workbook(
    rows: &[DailyRecordDto],
    month: Option<&str>,
    status: Option<&str>,
) -> Result<Vec<u8>, XlsxError> {
    let mut workbook = Workbook::new();
    let sheet = workbook.add_worksheet();
    sheet.set_name("营业日报")?;

    let last_col = (COLUMNS.len() - 1) as u16;

    let title_fmt = Format::new()
        .set_bold()
        .set_font_size(14)
        .set_font_color(Color::RGB(0x0B3B66))
        .set_background_color(Color::RGB(0xE8F1FC))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_border_bottom(FormatBorder::Thin);

    let header_fmt = Format::new()
        .set_bold()
        .set_font_size(10)
        .set_font_color(Color::White)
        .set_background_color(Color::RGB(0x1652A8))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap()
        .set_border(FormatBorder::Thin);

    let text_fmt = Format::new()
        .set_font_size(10)
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin);

    let text_left_fmt = Format::new()
        .set_font_size(10)
        .set_align(FormatAlign::Left)
        .set_align(FormatAlign::VerticalCenter)
        .set_text_wrap()
        .set_border(FormatBorder::Thin);

    let money_fmt = Format::new()
        .set_font_size(10)
        .set_num_format("#,##0.00")
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin);

    let neg_money_fmt = Format::new()
        .set_font_size(10)
        .set_font_color(Color::RGB(0xDC2626))
        .set_num_format("#,##0.00")
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin);

    let int_fmt = Format::new()
        .set_font_size(10)
        .set_num_format("#,##0")
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin);

    let pct_fmt = Format::new()
        .set_font_size(10)
        .set_num_format("0.00%")
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin);

    let elec_rate_fmt = Format::new()
        .set_font_size(10)
        .set_num_format("0.0000")
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin);

    let total_label_fmt = Format::new()
        .set_bold()
        .set_font_size(10)
        .set_font_color(Color::RGB(0x0B3B66))
        .set_background_color(Color::RGB(0xEFF6FF))
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin)
        .set_border_top(FormatBorder::Medium);

    let total_money_fmt = Format::new()
        .set_bold()
        .set_font_size(10)
        .set_font_color(Color::RGB(0x0B3B66))
        .set_background_color(Color::RGB(0xEFF6FF))
        .set_num_format("#,##0.00")
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin)
        .set_border_top(FormatBorder::Medium);

    let total_int_fmt = Format::new()
        .set_bold()
        .set_font_size(10)
        .set_font_color(Color::RGB(0x0B3B66))
        .set_background_color(Color::RGB(0xEFF6FF))
        .set_num_format("#,##0")
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin)
        .set_border_top(FormatBorder::Medium);

    let total_pct_fmt = Format::new()
        .set_bold()
        .set_font_size(10)
        .set_font_color(Color::RGB(0x0B3B66))
        .set_background_color(Color::RGB(0xEFF6FF))
        .set_num_format("0.00%")
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin)
        .set_border_top(FormatBorder::Medium);

    let total_elec_rate_fmt = Format::new()
        .set_bold()
        .set_font_size(10)
        .set_font_color(Color::RGB(0x0B3B66))
        .set_background_color(Color::RGB(0xEFF6FF))
        .set_num_format("0.0000")
        .set_align(FormatAlign::Right)
        .set_align(FormatAlign::VerticalCenter)
        .set_border(FormatBorder::Thin)
        .set_border_top(FormatBorder::Medium);

    let scope_month = month
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("全部月份");
    let scope_status = status
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!(" · 状态：{}", status_label(s)))
        .unwrap_or_default();
    let exported_at = (Utc::now() + Duration::hours(8)).format("%Y-%m-%d %H:%M");
    let title = format!(
        "糯米电竞营业日报（{scope_month}{scope_status} · 共 {} 条 · 导出于 {exported_at}）",
        rows.len()
    );
    sheet.set_row_height(0, 30.0)?;
    sheet.merge_range(0, 0, 0, last_col, &title, &title_fmt)?;

    sheet.set_row_height(HEADER_ROW, 32.0)?;
    for (idx, (label, width)) in COLUMNS.iter().enumerate() {
        let col = idx as u16;
        sheet.set_column_width(col, *width)?;
        sheet.write_string_with_format(HEADER_ROW, col, *label, &header_fmt)?;
    }

    let mut sum_seat_count: i64 = 0;
    let mut sum_net_fee_third_party = Decimal::ZERO;
    let mut sum_net_fee_cash = Decimal::ZERO;
    let mut sum_net_fee_offline = Decimal::ZERO;
    let mut sum_meituan = Decimal::ZERO;
    let mut sum_douyin = Decimal::ZERO;
    let mut sum_online_group = Decimal::ZERO;
    let mut sum_net_fee_total = Decimal::ZERO;
    let mut sum_noodle = Decimal::ZERO;
    let mut sum_snacks = Decimal::ZERO;
    let mut sum_fridge = Decimal::ZERO;
    let mut sum_homemade = Decimal::ZERO;
    let mut sum_fried_rice = Decimal::ZERO;
    let mut sum_ice_cream = Decimal::ZERO;
    let mut sum_errand = Decimal::ZERO;
    let mut sum_water_bar = Decimal::ZERO;
    let mut sum_prize = Decimal::ZERO;
    let mut sum_voucher_deduction = Decimal::ZERO;
    let mut sum_normal_goods = Decimal::ZERO;
    let mut sum_peripherals = Decimal::ZERO;
    let mut sum_goods_total = Decimal::ZERO;
    let mut sum_total_revenue = Decimal::ZERO;
    let mut sum_voucher_gift = Decimal::ZERO;
    let mut sum_third_party_total = Decimal::ZERO;
    let mut sum_cash_deposit = Decimal::ZERO;
    let mut sum_boss_reward = Decimal::ZERO;
    let mut sum_recharge_gift = Decimal::ZERO;
    let mut sum_net_fee_grand = Decimal::ZERO;
    let mut sum_consumption = Decimal::ZERO;
    let mut sum_online_count: i64 = 0;
    let mut sum_online_duration = Decimal::ZERO;
    let mut sum_drink_cups: i64 = 0;
    let mut sum_new_members: i64 = 0;
    let mut sum_electricity = Decimal::ZERO;
    let mut sum_elec_seats = Decimal::ZERO;
    let mut sum_elec_duration = Decimal::ZERO;
    let mut has_electricity = false;

    for (i, row) in rows.iter().enumerate() {
        let r = DATA_START_ROW + i as u32;
        sheet.set_row_height(r, 20.0)?;

        let approved_at = row
            .approved_at
            .map(|dt| {
                (dt + Duration::hours(8))
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string()
            })
            .unwrap_or_else(|| "-".to_owned());
        let inp = &row.input;
        let calc = &row.calculated;

        // 基础信息
        sheet.write_string_with_format(r, 0, &row.business_date, &text_fmt)?;
        sheet.write_string_with_format(r, 1, &row.store_name, &text_left_fmt)?;
        sheet.write_number_with_format(r, 2, row.seat_count as f64, &int_fmt)?;
        sheet.write_string_with_format(r, 3, status_label(&row.status), &text_fmt)?;
        sheet.write_string_with_format(r, 4, source_label(&row.source_type), &text_fmt)?;
        sheet.write_string_with_format(
            r,
            5,
            row.created_by_name.as_deref().unwrap_or("-"),
            &text_fmt,
        )?;
        sheet.write_string_with_format(
            r,
            6,
            row.approved_by_name.as_deref().unwrap_or("-"),
            &text_fmt,
        )?;
        sheet.write_string_with_format(r, 7, &approved_at, &text_fmt)?;

        // 网费收入
        sheet.write_number_with_format(r, 8, to_f64(inp.net_fee_third_party), &money_fmt)?;
        let cash_fmt = if inp.net_fee_cash < Decimal::ZERO {
            &neg_money_fmt
        } else {
            &money_fmt
        };
        sheet.write_number_with_format(r, 9, to_f64(inp.net_fee_cash), cash_fmt)?;
        sheet.write_number_with_format(r, 10, to_f64(calc.net_fee_offline), &money_fmt)?;
        sheet.write_number_with_format(r, 11, to_f64(inp.meituan_amount), &money_fmt)?;
        sheet.write_number_with_format(r, 12, to_f64(inp.douyin_amount), &money_fmt)?;
        sheet.write_number_with_format(r, 13, to_f64(calc.online_group_total), &money_fmt)?;
        sheet.write_number_with_format(r, 14, to_f64(calc.net_fee_total), &money_fmt)?;

        // 商品收入
        sheet.write_number_with_format(r, 15, to_f64(inp.noodle_sausage_tissue), &money_fmt)?;
        sheet.write_number_with_format(r, 16, to_f64(inp.snacks), &money_fmt)?;
        sheet.write_number_with_format(r, 17, to_f64(inp.fridge_drinks), &money_fmt)?;
        sheet.write_number_with_format(r, 18, to_f64(inp.homemade_goods), &money_fmt)?;
        sheet.write_number_with_format(r, 19, to_f64(inp.fried_rice_bowls), &money_fmt)?;
        sheet.write_number_with_format(r, 20, to_f64(inp.ice_cream), &money_fmt)?;
        sheet.write_number_with_format(r, 21, to_f64(inp.errand_cigarette_betelnut), &money_fmt)?;
        sheet.write_number_with_format(r, 22, to_f64(inp.water_bar_tea), &money_fmt)?;
        sheet.write_number_with_format(r, 23, to_f64(inp.goods_prize), &money_fmt)?;
        let ded_fmt = if inp.goods_voucher_deduction < Decimal::ZERO {
            &neg_money_fmt
        } else {
            &money_fmt
        };
        sheet.write_number_with_format(r, 24, to_f64(inp.goods_voucher_deduction), ded_fmt)?;
        sheet.write_number_with_format(r, 25, to_f64(calc.normal_goods_total), &money_fmt)?;
        sheet.write_number_with_format(r, 26, to_f64(inp.custom_peripherals), &money_fmt)?;
        sheet.write_number_with_format(r, 27, to_f64(calc.goods_total), &money_fmt)?;

        // 汇总与对账
        sheet.write_number_with_format(r, 28, to_f64(calc.total_revenue), &money_fmt)?;
        sheet.write_number_with_format(r, 29, to_f64(inp.voucher_gift_amount), &money_fmt)?;
        sheet.write_number_with_format(r, 30, to_f64(inp.third_party_total), &money_fmt)?;
        let deposit_fmt = if calc.cash_should_deposit < Decimal::ZERO {
            &neg_money_fmt
        } else {
            &money_fmt
        };
        sheet.write_number_with_format(r, 31, to_f64(calc.cash_should_deposit), deposit_fmt)?;
        sheet.write_number_with_format(r, 32, to_f64(inp.boss_reward), &money_fmt)?;
        sheet.write_number_with_format(r, 33, to_f64(inp.recharge_gift), &money_fmt)?;
        sheet.write_number_with_format(r, 34, to_f64(calc.net_fee_grand_total), &money_fmt)?;
        sheet.write_number_with_format(r, 35, to_f64(inp.net_fee_consumption), &money_fmt)?;

        // 上机与效率
        sheet.write_number_with_format(r, 36, inp.online_count as f64, &int_fmt)?;
        sheet.write_number_with_format(r, 37, to_f64(inp.online_duration), &money_fmt)?;
        sheet.write_number_with_format(r, 38, inp.drink_cups as f64, &int_fmt)?;
        sheet.write_number_with_format(r, 39, to_f64(calc.order_rate), &pct_fmt)?;
        sheet.write_number_with_format(r, 40, to_f64(calc.avg_duration), &money_fmt)?;
        sheet.write_number_with_format(r, 41, to_f64(calc.avg_spend_per_person), &money_fmt)?;
        sheet.write_number_with_format(r, 42, to_f64(calc.occupancy_rate), &pct_fmt)?;
        sheet.write_number_with_format(r, 43, to_f64(calc.revenue_per_seat), &money_fmt)?;
        sheet.write_number_with_format(r, 44, inp.new_members as f64, &int_fmt)?;

        if let Some(elec) = inp.electricity_usage {
            has_electricity = true;
            sum_electricity += elec;
            sum_elec_seats += Decimal::from(row.seat_count.max(0));
            sum_elec_duration += inp.online_duration;
            sheet.write_number_with_format(r, 45, to_f64(elec), &money_fmt)?;
        } else {
            sheet.write_string_with_format(r, 45, "-", &text_fmt)?;
        }
        if let Some(elec_day) = calc.electricity_per_seat_day {
            sheet.write_number_with_format(r, 46, to_f64(elec_day), &money_fmt)?;
        } else {
            sheet.write_string_with_format(r, 46, "-", &text_fmt)?;
        }
        if let Some(elec_hour) = calc.electricity_per_seat_hour {
            sheet.write_number_with_format(r, 47, to_f64(elec_hour), &elec_rate_fmt)?;
        } else {
            sheet.write_string_with_format(r, 47, "-", &text_fmt)?;
        }
        sheet.write_string_with_format(
            r,
            48,
            row.remark.as_deref().unwrap_or(""),
            &text_left_fmt,
        )?;

        sum_seat_count += i64::from(row.seat_count.max(0));
        sum_net_fee_third_party += inp.net_fee_third_party;
        sum_net_fee_cash += inp.net_fee_cash;
        sum_net_fee_offline += calc.net_fee_offline;
        sum_meituan += inp.meituan_amount;
        sum_douyin += inp.douyin_amount;
        sum_online_group += calc.online_group_total;
        sum_net_fee_total += calc.net_fee_total;
        sum_noodle += inp.noodle_sausage_tissue;
        sum_snacks += inp.snacks;
        sum_fridge += inp.fridge_drinks;
        sum_homemade += inp.homemade_goods;
        sum_fried_rice += inp.fried_rice_bowls;
        sum_ice_cream += inp.ice_cream;
        sum_errand += inp.errand_cigarette_betelnut;
        sum_water_bar += inp.water_bar_tea;
        sum_prize += inp.goods_prize;
        sum_voucher_deduction += inp.goods_voucher_deduction;
        sum_normal_goods += calc.normal_goods_total;
        sum_peripherals += inp.custom_peripherals;
        sum_goods_total += calc.goods_total;
        sum_total_revenue += calc.total_revenue;
        sum_voucher_gift += inp.voucher_gift_amount;
        sum_third_party_total += inp.third_party_total;
        sum_cash_deposit += calc.cash_should_deposit;
        sum_boss_reward += inp.boss_reward;
        sum_recharge_gift += inp.recharge_gift;
        sum_net_fee_grand += calc.net_fee_grand_total;
        sum_consumption += inp.net_fee_consumption;
        sum_online_count += i64::from(inp.online_count.max(0));
        sum_online_duration += inp.online_duration;
        sum_drink_cups += i64::from(inp.drink_cups.max(0));
        sum_new_members += i64::from(inp.new_members.max(0));
    }

    let total_row = DATA_START_ROW + rows.len() as u32;
    sheet.set_row_height(total_row, 24.0)?;
    sheet.write_string_with_format(total_row, 0, "合计 / 均值", &total_label_fmt)?;
    for col in 1..=7 {
        sheet.write_string_with_format(total_row, col, "", &total_label_fmt)?;
    }

    let online_count_dec = Decimal::from(sum_online_count);
    let seat_total_dec = Decimal::from(sum_seat_count);
    let seat_hours_dec = seat_total_dec * Decimal::from(24);
    let avg_order_rate = safe_ratio(Decimal::from(sum_drink_cups), online_count_dec, 4);
    let avg_duration = safe_ratio(sum_online_duration, online_count_dec, 2);
    let avg_spend = safe_ratio(sum_total_revenue, online_count_dec, 2);
    let avg_occupancy = safe_ratio(sum_online_duration, seat_hours_dec, 4);
    let avg_rev_per_seat = safe_ratio(sum_total_revenue, seat_total_dec, 2);

    sheet.write_number_with_format(total_row, 8, to_f64(sum_net_fee_third_party), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 9, to_f64(sum_net_fee_cash), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 10, to_f64(sum_net_fee_offline), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 11, to_f64(sum_meituan), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 12, to_f64(sum_douyin), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 13, to_f64(sum_online_group), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 14, to_f64(sum_net_fee_total), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 15, to_f64(sum_noodle), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 16, to_f64(sum_snacks), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 17, to_f64(sum_fridge), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 18, to_f64(sum_homemade), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 19, to_f64(sum_fried_rice), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 20, to_f64(sum_ice_cream), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 21, to_f64(sum_errand), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 22, to_f64(sum_water_bar), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 23, to_f64(sum_prize), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 24, to_f64(sum_voucher_deduction), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 25, to_f64(sum_normal_goods), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 26, to_f64(sum_peripherals), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 27, to_f64(sum_goods_total), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 28, to_f64(sum_total_revenue), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 29, to_f64(sum_voucher_gift), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 30, to_f64(sum_third_party_total), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 31, to_f64(sum_cash_deposit), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 32, to_f64(sum_boss_reward), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 33, to_f64(sum_recharge_gift), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 34, to_f64(sum_net_fee_grand), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 35, to_f64(sum_consumption), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 36, sum_online_count as f64, &total_int_fmt)?;
    sheet.write_number_with_format(total_row, 37, to_f64(sum_online_duration), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 38, sum_drink_cups as f64, &total_int_fmt)?;
    sheet.write_number_with_format(total_row, 39, to_f64(avg_order_rate), &total_pct_fmt)?;
    sheet.write_number_with_format(total_row, 40, to_f64(avg_duration), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 41, to_f64(avg_spend), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 42, to_f64(avg_occupancy), &total_pct_fmt)?;
    sheet.write_number_with_format(total_row, 43, to_f64(avg_rev_per_seat), &total_money_fmt)?;
    sheet.write_number_with_format(total_row, 44, sum_new_members as f64, &total_int_fmt)?;

    if has_electricity {
        sheet.write_number_with_format(total_row, 45, to_f64(sum_electricity), &total_money_fmt)?;
        let avg_elec_day = safe_ratio(sum_electricity, sum_elec_seats, 2);
        sheet.write_number_with_format(total_row, 46, to_f64(avg_elec_day), &total_money_fmt)?;
        let avg_elec_hour = safe_ratio(sum_electricity, sum_elec_duration, 4);
        sheet.write_number_with_format(
            total_row,
            47,
            to_f64(avg_elec_hour),
            &total_elec_rate_fmt,
        )?;
    } else {
        sheet.write_string_with_format(total_row, 45, "-", &total_label_fmt)?;
        sheet.write_string_with_format(total_row, 46, "-", &total_label_fmt)?;
        sheet.write_string_with_format(total_row, 47, "-", &total_label_fmt)?;
    }
    sheet.write_string_with_format(total_row, 48, "", &total_label_fmt)?;

    sheet.set_freeze_panes(DATA_START_ROW, 1)?;
    workbook.save_to_buffer()
}

#[cfg(test)]
mod tests {
    use super::*;
    use business::calc::{DailyRawInput, calculate_daily_with_hours};
    use std::str::FromStr;
    use uuid::Uuid;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).expect("valid decimal")
    }

    fn sample_record() -> DailyRecordDto {
        let input = DailyRawInput {
            net_fee_third_party: d("945.00"),
            net_fee_cash: d("-20.00"),
            meituan_amount: d("882.66"),
            douyin_amount: d("573.07"),
            noodle_sausage_tissue: d("114.00"),
            snacks: d("64.50"),
            fridge_drinks: d("301.00"),
            homemade_goods: d("63.00"),
            fried_rice_bowls: d("185.10"),
            ice_cream: d("0.00"),
            errand_cigarette_betelnut: d("386.00"),
            water_bar_tea: d("138.00"),
            goods_prize: d("2.00"),
            goods_voucher_deduction: d("-170.30"),
            custom_peripherals: d("0.00"),
            voucher_gift_amount: d("5558.00"),
            third_party_total: d("2024.70"),
            boss_reward: d("0.00"),
            recharge_gift: d("11041.95"),
            net_fee_consumption: d("11505.60"),
            online_count: 153,
            online_duration: d("787.30"),
            drink_cups: 20,
            new_members: 12,
            electricity_usage: Some(d("472.00")),
        };
        let calculated = calculate_daily_with_hours(&input, 87, 24);
        DailyRecordDto {
            id: Uuid::new_v4(),
            store_id: Uuid::new_v4(),
            store_name: "糯米电竞合肥高铁西站店".to_owned(),
            seat_count: 87,
            business_date: "2026-12-01".to_owned(),
            status: "APPROVED".to_owned(),
            version: 1,
            source_type: "ADMIN_WEB".to_owned(),
            remark: Some("测试导出".to_owned()),
            created_by: Some(Uuid::new_v4()),
            created_by_name: Some("王大锤".to_owned()),
            submitted_by: None,
            submitted_at: None,
            approved_by: None,
            approved_by_name: Some("吴彦祖".to_owned()),
            approved_at: Some(Utc::now()),
            input,
            calculated,
            reviews: vec![],
            created_at: Utc::now(),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn builds_valid_xlsx_for_empty_and_populated_rows() {
        let empty = build_dailies_workbook(&[], Some("2026-12"), None).expect("empty xlsx");
        assert!(empty.starts_with(b"PK\x03\x04"));

        let filled = build_dailies_workbook(&[sample_record()], Some("2026-12"), Some("APPROVED"))
            .expect("populated xlsx");
        assert!(filled.starts_with(b"PK\x03\x04"));
        assert!(filled.len() > empty.len());
    }

    #[test]
    fn builds_expected_export_filenames() {
        let (ascii, cn) = build_export_filename(Some("2026-12"), Some("APPROVED"));
        assert_eq!(ascii, "daily-reports_2026-12_approved.xlsx");
        assert_eq!(cn, "营业日报_2026-12_已通过.xlsx");
    }
}
