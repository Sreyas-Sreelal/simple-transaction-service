use sqlx::types::time::OffsetDateTime;
use uuid::Uuid;

#[derive(sqlx::FromRow, serde::Serialize)]
pub struct Account {
    pub id: Uuid,
    pub business_id: Uuid,
    pub name: String,
    pub balance: i64,
    pub created_at: OffsetDateTime,
}
