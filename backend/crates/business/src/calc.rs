//! 乐活街店营业日报统一 Decimal 计算引擎（V1.2 第 9 节）
//! 严禁使用 f32/f64 计算正式金额或比率。
//! 网费收入现金按用户输入原样参与加法（支持正数/负数/零）。

use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyRawInput {
    pub net_fee_third_party: Decimal,
    pub net_fee_cash: Decimal,
    pub meituan_amount: Decimal,
    pub douyin_amount: Decimal,
    pub noodle_sausage_tissue: Decimal,
    pub snacks: Decimal,
    pub fridge_drinks: Decimal,
    pub homemade_goods: Decimal,
    pub errand_cigarette_betelnut: Decimal,
    pub rice_noodles: Decimal,
    pub tea_water: Decimal,
    pub prize_parking_voucher: Decimal,
    pub voucher_gift_amount: Decimal,
    pub third_party_total: Decimal,
    pub boss_reward: Decimal,
    pub recharge_gift: Decimal,
    pub net_fee_consumption: Decimal,
    pub online_count: i32,
    pub online_duration: Decimal,
    pub drink_cups: i32,
    pub new_members: i32,
    #[serde(default)]
    pub electricity_usage: Option<Decimal>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyCalculated {
    pub net_fee_offline: Decimal,
    pub online_group_total: Decimal,
    pub net_fee_total: Decimal,
    pub normal_goods_total: Decimal,
    pub goods_total: Decimal,
    pub total_revenue: Decimal,
    pub cash_should_deposit: Decimal,
    pub net_fee_grand_total: Decimal,
    /// 小数比率（例如 0.0088 代表 0.88%）
    pub order_rate: Decimal,
    pub avg_duration: Decimal,
    pub avg_spend_per_person: Decimal,
    /// 小数比率（例如 0.6306 代表 63.06%）
    pub occupancy_rate: Decimal,
    pub revenue_per_seat: Decimal,
    pub electricity_per_seat_hour: Option<Decimal>,
}

fn round_scale(value: Decimal, scale: u32) -> Decimal {
    value.round_dp_with_strategy(scale, RoundingStrategy::MidpointAwayFromZero)
}

fn safe_div(numerator: Decimal, denominator: Decimal, scale: u32) -> Decimal {
    if denominator.is_zero() {
        return Decimal::ZERO.round_dp(scale);
    }
    round_scale(numerator / denominator, scale)
}

/// 统一计算全部衍生指标，全部金额精度为 2 位小数，比率精度为 4 位小数。
pub fn calculate_daily(input: &DailyRawInput, seat_count: i32) -> DailyCalculated {
    let net_fee_offline = round_scale(input.net_fee_third_party + input.net_fee_cash, 2);
    let online_group_total = round_scale(input.meituan_amount + input.douyin_amount, 2);
    let net_fee_total = round_scale(net_fee_offline + online_group_total, 2);

    let normal_goods_total = round_scale(
        input.noodle_sausage_tissue + input.snacks + input.fridge_drinks + input.homemade_goods,
        2,
    );
    let goods_total = round_scale(
        normal_goods_total
            + input.errand_cigarette_betelnut
            + input.rice_noodles
            + input.tea_water
            + input.prize_parking_voucher,
        2,
    );

    let total_revenue = round_scale(net_fee_total + goods_total, 2);
    let cash_should_deposit = round_scale(
        total_revenue - online_group_total - input.third_party_total,
        2,
    );
    let net_fee_grand_total =
        round_scale(net_fee_total + input.boss_reward + input.recharge_gift, 2);

    let online_count_dec = Decimal::from(input.online_count.max(0));
    let drink_cups_dec = Decimal::from(input.drink_cups.max(0));
    let seat_dec = Decimal::from(seat_count.max(0));
    let seat_hours = seat_dec * Decimal::from(24);

    let order_rate = safe_div(drink_cups_dec, online_count_dec, 4);
    let avg_duration = safe_div(input.online_duration, online_count_dec, 2);
    let avg_spend_per_person = safe_div(total_revenue, online_count_dec, 2);
    let occupancy_rate = safe_div(input.online_duration, seat_hours, 4);
    let revenue_per_seat = safe_div(total_revenue, seat_dec, 2);

    let electricity_per_seat_hour = input.electricity_usage.map(|u| safe_div(u, seat_hours, 4));

    DailyCalculated {
        net_fee_offline,
        online_group_total,
        net_fee_total,
        normal_goods_total,
        goods_total,
        total_revenue,
        cash_should_deposit,
        net_fee_grand_total,
        order_rate,
        avg_duration,
        avg_spend_per_person,
        occupancy_rate,
        revenue_per_seat,
        electricity_per_seat_hour,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    fn d(s: &str) -> Decimal {
        Decimal::from_str(s).expect("valid decimal")
    }

    #[test]
    fn reconciles_feb_01_row_1_exactly() {
        let input = DailyRawInput {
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
        };

        let calc = calculate_daily(&input, 75);
        assert_eq!(calc.net_fee_offline, d("2448.00"));
        assert_eq!(calc.online_group_total, d("563.77"));
        assert_eq!(calc.net_fee_total, d("3011.77"));
        assert_eq!(calc.normal_goods_total, d("839.50"));
        assert_eq!(calc.goods_total, d("1388.50"));
        assert_eq!(calc.total_revenue, d("4400.27"));
        assert_eq!(calc.cash_should_deposit, d("650.50"));
        assert_eq!(calc.net_fee_grand_total, d("6891.71"));
        assert_eq!(calc.order_rate, d("0.0088"));
        assert_eq!(calc.avg_duration, d("4.82"));
        assert_eq!(calc.avg_spend_per_person, d("38.94"));
        assert_eq!(calc.occupancy_rate, d("0.3024"));
        assert_eq!(calc.revenue_per_seat, d("58.67"));
    }

    #[test]
    fn reconciles_negative_net_fee_cash_row_18() {
        let input = DailyRawInput {
            net_fee_third_party: d("3350.00"),
            net_fee_cash: d("-59.00"),
            meituan_amount: d("802.13"),
            douyin_amount: d("314.15"),
            noodle_sausage_tissue: d("74.50"),
            snacks: d("154.50"),
            fridge_drinks: d("587.00"),
            homemade_goods: d("8.00"),
            errand_cigarette_betelnut: d("322.00"),
            rice_noodles: d("246.00"),
            tea_water: d("180.00"),
            prize_parking_voucher: d("65.20"),
            voucher_gift_amount: d("199.00"),
            third_party_total: d("4920.70"),
            boss_reward: d("0.00"),
            recharge_gift: d("6460.98"),
            net_fee_consumption: d("10079.32"),
            online_count: 217,
            online_duration: d("972.38"),
            drink_cups: 1,
            new_members: 30,
            electricity_usage: None,
        };

        let calc = calculate_daily(&input, 75);
        assert_eq!(calc.net_fee_offline, d("3291.00"));
        assert_eq!(calc.online_group_total, d("1116.28"));
        assert_eq!(calc.net_fee_total, d("4407.28"));
        assert_eq!(calc.normal_goods_total, d("824.00"));
        assert_eq!(calc.goods_total, d("1637.20"));
        assert_eq!(calc.total_revenue, d("6044.48"));
        assert_eq!(calc.cash_should_deposit, d("7.50"));
        assert_eq!(calc.net_fee_grand_total, d("10868.26"));
        assert_eq!(calc.order_rate, d("0.0046"));
        assert_eq!(calc.avg_duration, d("4.48"));
        assert_eq!(calc.avg_spend_per_person, d("27.85"));
    }

    #[test]
    fn handles_zero_denominators_safely() {
        let input = DailyRawInput {
            net_fee_third_party: d("0"),
            net_fee_cash: d("0"),
            meituan_amount: d("0"),
            douyin_amount: d("0"),
            noodle_sausage_tissue: d("0"),
            snacks: d("0"),
            fridge_drinks: d("0"),
            homemade_goods: d("0"),
            errand_cigarette_betelnut: d("0"),
            rice_noodles: d("0"),
            tea_water: d("0"),
            prize_parking_voucher: d("0"),
            voucher_gift_amount: d("0"),
            third_party_total: d("0"),
            boss_reward: d("0"),
            recharge_gift: d("0"),
            net_fee_consumption: d("0"),
            online_count: 0,
            online_duration: d("0"),
            drink_cups: 0,
            new_members: 0,
            electricity_usage: Some(d("100")),
        };

        let calc = calculate_daily(&input, 0);
        assert_eq!(calc.order_rate, Decimal::ZERO);
        assert_eq!(calc.avg_duration, Decimal::ZERO);
        assert_eq!(calc.avg_spend_per_person, Decimal::ZERO);
        assert_eq!(calc.occupancy_rate, Decimal::ZERO);
        assert_eq!(calc.revenue_per_seat, Decimal::ZERO);
        assert_eq!(calc.electricity_per_seat_hour, Some(Decimal::ZERO));
    }
}
