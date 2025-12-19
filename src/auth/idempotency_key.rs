use axum::{
    extract::FromRequestParts,
    http::{StatusCode, request::Parts},
};
use sha2::{Digest, Sha256};
use uuid::Uuid;

pub enum IdempotencyOutcome {
    Acquired,
    Replay(Option<serde_json::Value>),
    InProgress,
    Conflict,
}

pub async fn acquire_idempotency_key(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    business_id: Uuid,
    key: &str,
    request_hash: &str,
) -> Result<IdempotencyOutcome, sqlx::Error> {
    let existing = sqlx::query!(
        r#"
        SELECT status, request_hash, response
        FROM idempotency_keys
        WHERE business_id = $1 AND key = $2
        "#,
        business_id,
        key
    )
    .fetch_optional(&mut **tx)
    .await?;

    if let Some(row) = existing {
        if row.request_hash != request_hash {
            return Ok(IdempotencyOutcome::Conflict);
        }

        if row.status == "completed" {
            return Ok(IdempotencyOutcome::Replay(row.response));
        }

        return Ok(IdempotencyOutcome::InProgress);
    }

    sqlx::query!(
        r#"
        INSERT INTO idempotency_keys (id, business_id, key, request_hash, status)
        VALUES ($1, $2, $3, $4, 'in_progress')
        "#,
        Uuid::new_v4(),
        business_id,
        key,
        request_hash
    )
    .execute(&mut **tx)
    .await?;

    Ok(IdempotencyOutcome::Acquired)
}

pub async fn complete_idempotency_key(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    business_id: Uuid,
    key: &str,
    response: serde_json::Value,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        r#"
        UPDATE idempotency_keys
        SET status = 'completed', response = $3, updated_at = now()
        WHERE business_id = $1 AND key = $2
        "#,
        business_id,
        key,
        response
    )
    .execute(&mut **tx)
    .await?;

    Ok(())
}

pub struct IdempotencyKeyHeader(pub String);

impl<S> FromRequestParts<S> for IdempotencyKeyHeader
where
    S: Send + Sync,
{
    type Rejection = StatusCode;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let key = parts
            .headers
            .get("Idempotency-Key")
            .and_then(|v| v.to_str().ok())
            .ok_or(StatusCode::BAD_REQUEST)?;

        Ok(Self(key.to_string()))
    }
}

pub fn request_hash(method: &str, path: &str, body: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(method);
    hasher.update(path);
    hasher.update(body);
    format!("{:x}", hasher.finalize())
}
