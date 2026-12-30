use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "daily_metrics")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub daily_id: Uuid,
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
    pub goods_voucher_deduction: Decimal,
    pub custom_peripherals: Decimal,
    pub voucher_gift_amount: Decimal,
    pub third_party_total: Decimal,
    pub boss_reward: Decimal,
    pub recharge_gift: Decimal,
    pub consumption_amount: Decimal,
    pub online_count: i32,
    pub online_duration: Decimal,
    pub drink_cups: i32,
    pub new_members: i32,
    pub electricity_usage: Option<Decimal>,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
