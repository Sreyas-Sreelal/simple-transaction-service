use crate::models::webhooks::{CreateWebhookRequest, WebhookEndpoint};
use sqlx::PgPool;
use uuid::Uuid;
use tracing::{debug, error, info, warn};

pub async fn create_webhook(
    pool: &PgPool,
    business_id: Uuid,
    req: CreateWebhookRequest,
) -> Result<WebhookEndpoint, sqlx::Error> {
    info!(
        business_id = %business_id,
        url = %req.url,
        "Creating webhook endpoint"
    );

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
    .await
    .map_err(|e| {
        error!(
            business_id = %business_id,
            error = %e,
            "Failed to create webhook"
        );
        e
    })?;

    info!(
        business_id = %business_id,
        webhook_id = %webhook.id,
        "Webhook created successfully"
    );

    Ok(webhook)
}

pub async fn list_webhooks(
    pool: &PgPool,
    business_id: Uuid,
) -> Result<Vec<WebhookEndpoint>, sqlx::Error> {
    debug!(
        business_id = %business_id,
        "Listing webhooks"
    );

    let webhooks = sqlx::query_as!(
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
    .map_err(|e| {
        error!(
            business_id = %business_id,
            error = %e,
            "Failed to list webhooks"
        );
        e
    })?;

    info!(
        business_id = %business_id,
        count = webhooks.len(),
        "Webhooks listed"
    );

    Ok(webhooks)
}

pub async fn delete_webhook(
    pool: &PgPool,
    business_id: Uuid,
    webhook_id: Uuid,
) -> Result<(), sqlx::Error> {
    info!(
        business_id = %business_id,
        webhook_id = %webhook_id,
        "Deleting webhook"
    );

    let result = sqlx::query!(
        "DELETE FROM webhook_endpoints WHERE business_id = $1 AND id = $2",
        business_id,
        webhook_id
    )
    .execute(pool)
    .await
    .map_err(|e| {
        error!(
            business_id = %business_id,
            webhook_id = %webhook_id,
            error = %e,
            "Failed to delete webhook"
        );
        e
    })?;

    if result.rows_affected() == 0 {
        warn!(
            business_id = %business_id,
            webhook_id = %webhook_id,
            "Webhook delete requested but no rows affected"
        );
    } else {
        info!(
            business_id = %business_id,
            webhook_id = %webhook_id,
            "Webhook deleted successfully"
        );
    }

    Ok(())
}
