use sea_orm::entity::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "import_batches")]
pub struct Model {
    #[sea_orm(primary_key, auto_increment = false)]
    pub id: Uuid,
    pub file_name: String,
    pub file_hash: String,
    pub import_type: String,
    pub import_mode: String,
    pub source_system: String,
    pub store_id: Uuid,
    pub date_from: Option<Date>,
    pub date_to: Option<Date>,
    pub imported_by: Option<Uuid>,
    pub total_rows: i32,
    pub valid_rows: i32,
    pub error_rows: i32,
    pub conflict_rows: i32,
    pub status: String,
    pub storage_key: String,
    pub created_at: DateTimeUtc,
    pub updated_at: DateTimeUtc,
    pub confirmed_at: Option<DateTimeUtc>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
