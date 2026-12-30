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
    pub fried_rice_bowls: Decimal,
    pub ice_cream: Decimal,
    pub errand_cigarette_betelnut: Decimal,
    pub water_bar_tea: Decimal,
    pub goods_prize: Decimal,
    /// 商品卡券抵扣（允许负数，例如 -170.30）
    pub goods_voucher_deduction: Decimal,
    pub custom_peripherals: Decimal,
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
    /// 小数比率（例如 0.1307 代表 13.07%）
    pub order_rate: Decimal,
    pub avg_duration: Decimal,
    pub avg_spend_per_person: Decimal,
    /// 小数比率（例如 0.3771 代表 37.71%）
    pub occupancy_rate: Decimal,
    pub revenue_per_seat: Decimal,
    /// 日单机用电（度/台/天 = 用电量 ÷ 台数）
    pub electricity_per_seat_day: Option<Decimal>,
    /// 单位时长用电（度/上机小时 = 用电量 ÷ 上机总时长）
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

/// 统一计算全部衍生指标（默认按每日 24 小时营业）。
pub fn calculate_daily(input: &DailyRawInput, seat_count: i32) -> DailyCalculated {
    calculate_daily_with_hours(input, seat_count, 24)
}

/// 按门店实际机位数与每日营业小时计算衍生指标，金额保留 2 位小数，比率与单位能耗保留 4 位小数。
pub fn calculate_daily_with_hours(
    input: &DailyRawInput,
    seat_count: i32,
    daily_open_hours: i32,
) -> DailyCalculated {
    let net_fee_offline = round_scale(input.net_fee_third_party + input.net_fee_cash, 2);
    let online_group_total = round_scale(input.meituan_amount + input.douyin_amount, 2);
    let net_fee_total = round_scale(net_fee_offline + online_group_total, 2);

    let normal_goods_total = round_scale(
        input.noodle_sausage_tissue
            + input.snacks
            + input.fridge_drinks
            + input.homemade_goods
            + input.fried_rice_bowls
            + input.ice_cream
            + input.errand_cigarette_betelnut
            + input.water_bar_tea
            + input.goods_prize
            + input.goods_voucher_deduction,
        2,
    );
    let goods_total = round_scale(normal_goods_total + input.custom_peripherals, 2);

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
    let open_hours_dec = Decimal::from(daily_open_hours.clamp(1, 24));
    let seat_hours = seat_dec * open_hours_dec;

    let order_rate = safe_div(drink_cups_dec, online_count_dec, 4);
    let avg_duration = safe_div(input.online_duration, online_count_dec, 2);
    let avg_spend_per_person = safe_div(total_revenue, online_count_dec, 2);
    let occupancy_rate = safe_div(input.online_duration, seat_hours, 4);
    let revenue_per_seat = safe_div(total_revenue, seat_dec, 2);

    let electricity_per_seat_day = input.electricity_usage.map(|u| safe_div(u, seat_dec, 2));
    let electricity_per_seat_hour = input
        .electricity_usage
        .map(|u| safe_div(u, input.online_duration, 4));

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
        electricity_per_seat_day,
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
    fn reconciles_hefei_west_dec_01() {
        let input = DailyRawInput {
            net_fee_third_party: d("945.00"),
            net_fee_cash: d("0.00"),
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

        let calc = calculate_daily_with_hours(&input, 87, 24);
        assert_eq!(calc.net_fee_offline, d("945.00"));
        assert_eq!(calc.online_group_total, d("1455.73"));
        assert_eq!(calc.net_fee_total, d("2400.73"));
        assert_eq!(calc.normal_goods_total, d("1083.30"));
        assert_eq!(calc.goods_total, d("1083.30"));
        assert_eq!(calc.total_revenue, d("3484.03"));
        assert_eq!(calc.cash_should_deposit, d("3.60"));
        assert_eq!(calc.net_fee_grand_total, d("13442.68"));
        assert_eq!(calc.order_rate, d("0.1307"));
        assert_eq!(calc.avg_duration, d("5.15"));
        assert_eq!(calc.avg_spend_per_person, d("22.77"));
        assert_eq!(calc.occupancy_rate, d("0.3771"));
        assert_eq!(calc.revenue_per_seat, d("40.05"));
        assert_eq!(calc.electricity_per_seat_day, Some(d("5.43")));
        assert_eq!(calc.electricity_per_seat_hour, Some(d("0.5995")));
    }

    #[test]
    fn reconciles_hefei_west_dec_02_negative_cash_and_deposit() {
        let input = DailyRawInput {
            net_fee_third_party: d("456.00"),
            net_fee_cash: d("-20.00"),
            meituan_amount: d("1191.89"),
            douyin_amount: d("249.42"),
            noodle_sausage_tissue: d("76.00"),
            snacks: d("71.00"),
            fridge_drinks: d("240.00"),
            homemade_goods: d("37.00"),
            fried_rice_bowls: d("250.40"),
            ice_cream: d("0.00"),
            errand_cigarette_betelnut: d("242.00"),
            water_bar_tea: d("57.00"),
            goods_prize: d("2.00"),
            goods_voucher_deduction: d("-176.10"),
            custom_peripherals: d("0.00"),
            voucher_gift_amount: d("523.00"),
            third_party_total: d("1243.20"),
            boss_reward: d("0.00"),
            recharge_gift: d("10041.70"),
            net_fee_consumption: d("8254.10"),
            online_count: 137,
            online_duration: d("615.13"),
            drink_cups: 11,
            new_members: 14,
            electricity_usage: Some(d("440.00")),
        };

        let calc = calculate_daily_with_hours(&input, 87, 24);
        assert_eq!(calc.net_fee_offline, d("436.00"));
        assert_eq!(calc.online_group_total, d("1441.31"));
        assert_eq!(calc.net_fee_total, d("1877.31"));
        assert_eq!(calc.normal_goods_total, d("799.30"));
        assert_eq!(calc.goods_total, d("799.30"));
        assert_eq!(calc.total_revenue, d("2676.61"));
        assert_eq!(calc.cash_should_deposit, d("-7.90"));
        assert_eq!(calc.net_fee_grand_total, d("11919.01"));
        assert_eq!(calc.order_rate, d("0.0803"));
        assert_eq!(calc.avg_duration, d("4.49"));
        assert_eq!(calc.avg_spend_per_person, d("19.54"));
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
            fried_rice_bowls: d("0"),
            ice_cream: d("0"),
            errand_cigarette_betelnut: d("0"),
            water_bar_tea: d("0"),
            goods_prize: d("0"),
            goods_voucher_deduction: d("0"),
            custom_peripherals: d("0"),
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
        assert_eq!(calc.electricity_per_seat_day, Some(Decimal::ZERO));
        assert_eq!(calc.electricity_per_seat_hour, Some(Decimal::ZERO));
    }
}
