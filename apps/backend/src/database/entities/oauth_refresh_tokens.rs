use sea_orm::{
  ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation,
  EnumIter, PrimaryKeyTrait, entity::prelude::Uuid,
  prelude::DateTimeWithTimeZone,
};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "oauth_refresh_tokens")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false)]
  pub id: Uuid,

  pub family_id: Uuid,

  #[sea_orm(unique)]
  pub token_hash: String,

  pub account_id: Uuid,

  pub client_id: Uuid,

  pub scope: String,

  pub resource: String,

  pub expires_at: DateTimeWithTimeZone,

  pub revoked_at: Option<DateTimeWithTimeZone>,

  pub replaced_by_id: Option<Uuid>,

  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
