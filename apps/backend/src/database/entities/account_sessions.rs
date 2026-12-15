use sea_orm::{
  ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation,
  EnumIter, PrimaryKeyTrait, entity::prelude::Uuid,
  prelude::DateTimeWithTimeZone,
};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "account_sessions")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false)]
  pub id: Uuid,

  pub account_id: Uuid,

  #[sea_orm(unique)]
  pub token_hash: String,

  pub expires_at: DateTimeWithTimeZone,

  pub revoked_at: Option<DateTimeWithTimeZone>,

  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
