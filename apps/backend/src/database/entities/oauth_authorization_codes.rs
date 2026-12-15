use sea_orm::{
  ActiveModelBehavior, DeriveEntityModel, DerivePrimaryKey, DeriveRelation,
  EnumIter, PrimaryKeyTrait, entity::prelude::Uuid,
  prelude::DateTimeWithTimeZone,
};

#[derive(Clone, Debug, PartialEq, Eq, DeriveEntityModel)]
#[sea_orm(table_name = "oauth_authorization_codes")]
pub struct Model {
  #[sea_orm(primary_key, auto_increment = false)]
  pub id: Uuid,

  #[sea_orm(unique)]
  pub code_hash: String,

  pub client_id: Uuid,

  pub account_id: Uuid,

  pub redirect_uri: String,

  pub scope: String,

  pub resource: String,

  pub code_challenge: String,

  pub code_challenge_method: String,

  pub expires_at: DateTimeWithTimeZone,

  pub consumed_at: Option<DateTimeWithTimeZone>,

  pub created_at: DateTimeWithTimeZone,
}

#[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
pub enum Relation {}

impl ActiveModelBehavior for ActiveModel {}
