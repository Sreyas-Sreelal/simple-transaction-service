#[derive(sqlx::FromRow)]
pub struct ApiKey {
    pub business_id: sqlx::types::Uuid,
    pub key_hash: String,
}
