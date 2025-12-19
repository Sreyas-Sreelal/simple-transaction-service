use crate::models::webhooks::{CreateWebhookRequest, WebhookEndpoint};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn create_webhook(
    pool: &PgPool,
    business_id: Uuid,
    req: CreateWebhookRequest,
) -> Result<WebhookEndpoint, sqlx::Error> {
    let webhook = sqlx::query_as!(
        WebhookEndpoint,
        r#"
        INSERT INTO webhook_endpoints (id, business_id, url)
        VALUES ($1, $2, $3)
        RETURNING id, business_id, url, created_at
        "#,
        Uuid::new_v4(),
        business_id,
        req.url
    )
    .fetch_one(pool)
    .await?;

    Ok(webhook)
}

pub async fn list_webhooks(
    pool: &PgPool,
    business_id: Uuid,
) -> Result<Vec<WebhookEndpoint>, sqlx::Error> {
    sqlx::query_as!(
        WebhookEndpoint,
        r#"
        SELECT id, business_id, url, created_at
        FROM webhook_endpoints
        WHERE business_id = $1
        ORDER BY created_at DESC
        "#,
        business_id
    )
    .fetch_all(pool)
    .await
}

pub async fn delete_webhook(
    pool: &PgPool,
    business_id: Uuid,
    webhook_id: Uuid,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM webhook_endpoints WHERE business_id = $1 AND id = $2",
        business_id,
        webhook_id
    )
    .execute(pool)
    .await?;

    Ok(())
}
