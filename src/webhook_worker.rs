use sqlx::PgPool;
use uuid::Uuid;

use crate::models::webhooks::WebhookEvent;

pub async fn enqueue_webhook_events(
    pool: &PgPool,
    business_id: Uuid,
    transaction_id: Uuid,
    payload: serde_json::Value,
) -> Result<(), sqlx::Error> {
    let webhooks = sqlx::query!(
        "SELECT id FROM webhook_endpoints WHERE business_id = $1",
        business_id
    )
    .fetch_all(pool)
    .await?;

    for wh in webhooks {
        sqlx::query!(
            r#"
            INSERT INTO webhook_events
            (id, business_id, transaction_id, webhook_id, payload)
            VALUES ($1, $2, $3, $4, $5)
            "#,
            Uuid::new_v4(),
            business_id,
            transaction_id,
            wh.id,
            payload.clone()
        )
        .execute(pool)
        .await?;
    }

    Ok(())
}

async fn fetch_pending_events(pool: &PgPool) -> Result<Vec<WebhookEvent>, sqlx::Error> {
    sqlx::query_as!(
        WebhookEvent,
        r#"
        SELECT
            e.id,
            e.payload,
            e.attempt_count,
            w.url
        FROM webhook_events e
        JOIN webhook_endpoints w ON w.id = e.webhook_id
        WHERE e.status = 'pending'
          AND e.attempt_count < 5
        ORDER BY e.created_at
        LIMIT 10
        FOR UPDATE SKIP LOCKED
        "#
    )
    .fetch_all(pool)
    .await
}
async fn mark_success(pool: &PgPool, id: Uuid) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE webhook_events SET status = 'success' WHERE id = $1",
        id
    )
    .execute(pool)
    .await?;
    Ok(())
}

async fn mark_failure(pool: &PgPool, id: Uuid, attempt: i32) -> Result<(), sqlx::Error> {
    let status = if attempt + 1 >= 5 {
        "failed"
    } else {
        "pending"
    };

    sqlx::query!(
        r#"
        UPDATE webhook_events
        SET attempt_count = attempt_count + 1,
            status = $2
        WHERE id = $1
        "#,
        id,
        status
    )
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn webhook_worker(pool: PgPool) {
    let client = reqwest::Client::new();

    loop {
        let events = fetch_pending_events(&pool).await.unwrap_or_default();

        if events.is_empty() {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            continue;
        }

        for event in events {
            let res = client.post(&event.url).json(&event.payload).send().await;

            match res {
                Ok(r) if r.status().is_success() => {
                    mark_success(&pool, event.id).await.ok();
                }
                Err(e) => {
                    dbg!(e);
                    mark_failure(&pool, event.id, event.attempt_count)
                        .await
                        .ok();
                }
                Ok(something) => {
                    dbg!(something);
                }
            }
        }
    }
}
