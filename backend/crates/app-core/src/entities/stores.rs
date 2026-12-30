use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "stores")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub store_code: String,
    pub store_name: String,
    pub address: Option<String>,
    pub status: i16,
    pub seat_count: i32,
    pub daily_open_hours: i16,
    pub meter_multiplier: Decimal,
    pub electricity_unit_price: Decimal,
    pub ota_commission_rate: Decimal,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
