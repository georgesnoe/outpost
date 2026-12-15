use sea_orm::{
  ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation,
  EnumIter, PrimaryKeyTrait, entity::prelude::Uuid,
  prelude::DateTimeWithTimeZone,
};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "oauth_access_tokens")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false)]
  pub jti: Uuid,

  pub family_id: Option<Uuid>,

  pub account_id: Uuid,

  pub client_id: Uuid,

  pub scope: String,

  pub resource: String,

  pub expires_at: DateTimeWithTimeZone,

  pub revoked_at: Option<DateTimeWithTimeZone>,

  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
