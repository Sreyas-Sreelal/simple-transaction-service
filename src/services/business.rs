use sqlx::PgPool;
use uuid::Uuid;
use tracing::{debug, error, info};

pub async fn create_business(
    db: &PgPool,
    name: &str,
) -> Result<Uuid, Box<dyn std::error::Error + Send + Sync>> {
    let business_id = Uuid::new_v4();

    info!(
        business_id = %business_id,
        business_name = %name,
        "Creating business"
    );

    let result = sqlx::query!(
        "INSERT INTO businesses (id, name) VALUES ($1, $2)",
        business_id,
        name
    )
    .execute(db)
    .await;

    match result {
        Ok(_) => {
            info!(
                business_id = %business_id,
                "Business created successfully"
            );
            Ok(business_id)
        }
        Err(err) => {
            error!(
                business_id = %business_id,
                error = %err,
                "Failed to create business"
            );
            Err(Box::new(err))
        }
    }
}

pub async fn insert_api_key(
    db: &PgPool,
    business_id: Uuid,
    prefix: &str,
    api_key: &str,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    debug!(
        business_id = %business_id,
        key_prefix = %prefix,
        "Inserting API key"
    );

    let result = sqlx::query!(
        r#"
        INSERT INTO api_keys (id, business_id, key_prefix, key_hash)
        VALUES ($1, $2, $3, $4)
        "#,
        Uuid::new_v4(),
        business_id,
        prefix,
        api_key,
    )
    .execute(db)
    .await;

    match result {
        Ok(_) => {
            info!(
                business_id = %business_id,
                key_prefix = %prefix,
                "API key inserted"
            );
            Ok(())
        }
        Err(err) => {
            error!(
                business_id = %business_id,
                key_prefix = %prefix,
                error = %err,
                "Failed to insert API key"
            );
            Err(Box::new(err))
        }
    }
}
