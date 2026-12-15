use sea_orm::{
  ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation,
  EnumIter, PrimaryKeyTrait, entity::prelude::Uuid,
  prelude::DateTimeWithTimeZone,
};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "devices")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false)]
  pub id: Uuid,

  pub account_id: Uuid,

  pub name: String,

  pub public_key: String,

  pub status: String,

  pub created_at: DateTimeWithTimeZone,

  pub updated_at: DateTimeWithTimeZone,

  pub revoked_at: Option<DateTimeWithTimeZone>,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
