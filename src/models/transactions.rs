use time::OffsetDateTime;
use uuid::Uuid;

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct AccountTransaction {
    pub id: Uuid,
    pub r#type: String,
    pub account_id: Option<Uuid>,
    pub from_account_id: Option<Uuid>,
    pub to_account_id: Option<Uuid>,
    pub amount: i64,
    pub reference: Option<String>,
    pub created_at: OffsetDateTime,
}
