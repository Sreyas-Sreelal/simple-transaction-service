use sqlx::PgPool;
use uuid::Uuid;

pub async fn create_business(db: &PgPool, name: &str) -> Result<Uuid, Box<dyn std::error::Error>> {
    let id = Uuid::new_v4();
    sqlx::query!("INSERT INTO businesses(id,name) VALUES($1, $2)", id, name)
        .execute(db)
        .await?;
    Ok(id)
}

pub async fn insert_api_key(
    db: &PgPool,
    business_id: Uuid,
    prefix: &str,
    api_key: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    sqlx::query!(
        "INSERT INTO api_keys (id, business_id, key_prefix, key_hash)
         VALUES ($1, $2, $3, $4)",
        Uuid::new_v4(),
        business_id,
        prefix,
        api_key
    )
    .execute(db)
    .await?;
    Ok(())
}
