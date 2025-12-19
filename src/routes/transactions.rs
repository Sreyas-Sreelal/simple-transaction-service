use axum::{
    Extension, Json,
    extract::{Query, State},
    http::StatusCode,
    response::IntoResponse,
};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    auth::{
        AuthContext,
        idempotency_key::{self, IdempotencyKeyHeader, IdempotencyOutcome},
    },
    models::transactions::AccountTransaction,
    services::transactions::list_transactions,
    webhook_worker::enqueue_webhook_events,
};

#[derive(serde::Deserialize, serde::Serialize)]
pub struct CreditRequest {
    pub account_id: Uuid,
    pub amount: i64,
    pub reference: Option<String>,
}

#[derive(serde::Deserialize, serde::Serialize)]
pub struct DebitRequest {
    pub account_id: Uuid,
    pub amount: i64,
    pub reference: Option<String>,
}

#[derive(serde::Deserialize, serde::Serialize)]
pub struct TransferRequest {
    pub from_account_id: Uuid,
    pub to_account_id: Uuid,
    pub amount: i64,
    pub reference: Option<String>,
}

#[derive(serde::Deserialize)]
pub struct ListTransactionsQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(serde::Serialize)]
pub struct TransactionResponse {
    pub id: Uuid,
    pub r#type: String,
    pub account_id: Option<Uuid>,
    pub from_account_id: Option<Uuid>,
    pub to_account_id: Option<Uuid>,
    pub amount: i64,
    pub reference: Option<String>,
    pub created_at: String,
}

impl From<AccountTransaction> for TransactionResponse {
    fn from(t: AccountTransaction) -> Self {
        Self {
            id: t.id,
            r#type: t.r#type,
            account_id: t.account_id,
            from_account_id: t.from_account_id,
            to_account_id: t.to_account_id,
            amount: t.amount,
            reference: t.reference,
            created_at: t.created_at.to_string(),
        }
    }
}

pub async fn credit(
    State(db): State<PgPool>,
    Extension(auth): Extension<AuthContext>,
    IdempotencyKeyHeader(idem_key): IdempotencyKeyHeader,
    Json(req): Json<CreditRequest>,
) -> impl IntoResponse {
    let body = match serde_json::to_string(&req) {
        Ok(b) => b,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };

    let request_hash = idempotency_key::request_hash("POST", "/transactions/credit", &body);
    let mut tx = match db.begin().await {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    match idempotency_key::acquire_idempotency_key(
        &mut tx,
        auth.business_id,
        &idem_key,
        &request_hash,
    )
    .await
    {
        Ok(IdempotencyOutcome::Replay(resp)) => {
            tx.rollback().await.ok();
            return Json(resp).into_response();
        }
        Ok(IdempotencyOutcome::InProgress) => {
            tx.rollback().await.ok();
            return StatusCode::CONFLICT.into_response();
        }
        Ok(IdempotencyOutcome::Conflict) => {
            tx.rollback().await.ok();
            return StatusCode::BAD_REQUEST.into_response();
        }
        Ok(IdempotencyOutcome::Acquired) => {}
        Err(_) => {
            tx.rollback().await.ok();
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }

    let txn = match crate::services::transactions::credit(
        &mut tx,
        auth.business_id,
        req.account_id,
        req.amount,
        req.reference,
    )
    .await
    {
        Ok(t) => t,
        Err(_) => {
            tx.rollback().await.ok();
            return StatusCode::BAD_REQUEST.into_response();
        }
    };

    let response_json = serde_json::to_value(&txn).unwrap();

    if idempotency_key::complete_idempotency_key(
        &mut tx,
        auth.business_id,
        &idem_key,
        response_json,
    )
    .await
    .is_err()
    {
        tx.rollback().await.ok();
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    if tx.commit().await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    enqueue_webhook_events(
        &db,
        auth.business_id,
        txn.id,
        serde_json::json!({
            "event": "transaction.created",
            "transaction_id": txn.id,
            "type": txn.r#type,
            "amount": txn.amount,
            "account_id": txn.account_id,
        }),
    )
    .await
    .ok();

    (StatusCode::CREATED, Json(txn)).into_response()
}

pub async fn debit(
    State(db): State<PgPool>,
    Extension(auth): Extension<AuthContext>,
    IdempotencyKeyHeader(idem_key): IdempotencyKeyHeader,
    Json(req): Json<DebitRequest>,
) -> impl IntoResponse {
    let body = match serde_json::to_string(&req) {
        Ok(b) => b,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };

    let request_hash = idempotency_key::request_hash("POST", "/transactions/debit", &body);
    let mut tx = match db.begin().await {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    match idempotency_key::acquire_idempotency_key(
        &mut tx,
        auth.business_id,
        &idem_key,
        &request_hash,
    )
    .await
    {
        Ok(IdempotencyOutcome::Replay(resp)) => {
            tx.rollback().await.ok();
            return Json(resp).into_response();
        }
        Ok(IdempotencyOutcome::InProgress) => {
            tx.rollback().await.ok();
            return StatusCode::CONFLICT.into_response();
        }
        Ok(IdempotencyOutcome::Conflict) => {
            tx.rollback().await.ok();
            return StatusCode::BAD_REQUEST.into_response();
        }
        Ok(IdempotencyOutcome::Acquired) => {}
        Err(_) => {
            tx.rollback().await.ok();
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }

    let txn = match crate::services::transactions::debit(
        &mut tx,
        auth.business_id,
        req.account_id,
        req.amount,
        req.reference,
    )
    .await
    {
        Ok(t) => t,
        Err(_) => {
            tx.rollback().await.ok();
            return StatusCode::BAD_REQUEST.into_response();
        }
    };

    let response_json = serde_json::to_value(&txn).unwrap();

    if idempotency_key::complete_idempotency_key(
        &mut tx,
        auth.business_id,
        &idem_key,
        response_json,
    )
    .await
    .is_err()
    {
        tx.rollback().await.ok();
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    if tx.commit().await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    enqueue_webhook_events(
        &db,
        auth.business_id,
        txn.id,
        serde_json::json!({
            "event": "transaction.created",
            "transaction_id": txn.id,
            "type": txn.r#type,
            "amount": txn.amount,
            "account_id": txn.account_id,
        }),
    )
    .await
    .ok();
    (StatusCode::CREATED, Json(txn)).into_response()
}

pub async fn transfer(
    State(db): State<PgPool>,
    Extension(auth): Extension<AuthContext>,
    IdempotencyKeyHeader(idem_key): IdempotencyKeyHeader,
    Json(req): Json<TransferRequest>,
) -> impl IntoResponse {
    let body = match serde_json::to_string(&req) {
        Ok(b) => b,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };

    let request_hash = idempotency_key::request_hash("POST", "/transactions/transfer", &body);

    let mut tx = match db.begin().await {
        Ok(tx) => tx,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    match idempotency_key::acquire_idempotency_key(
        &mut tx,
        auth.business_id,
        &idem_key,
        &request_hash,
    )
    .await
    {
        Ok(IdempotencyOutcome::Replay(resp)) => {
            tx.rollback().await.ok();
            return Json(resp).into_response();
        }
        Ok(IdempotencyOutcome::InProgress) => {
            tx.rollback().await.ok();
            return StatusCode::CONFLICT.into_response();
        }
        Ok(IdempotencyOutcome::Conflict) => {
            tx.rollback().await.ok();
            return StatusCode::BAD_REQUEST.into_response();
        }
        Ok(IdempotencyOutcome::Acquired) => {}
        Err(_) => {
            tx.rollback().await.ok();
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        }
    }

    let txn = match crate::services::transactions::transfer(
        &mut tx,
        auth.business_id,
        req.from_account_id,
        req.to_account_id,
        req.amount,
        req.reference,
    )
    .await
    {
        Ok(t) => t,
        Err(_) => {
            tx.rollback().await.ok();
            return StatusCode::BAD_REQUEST.into_response();
        }
    };

    let response_json = serde_json::to_value(&txn).unwrap();

    if idempotency_key::complete_idempotency_key(
        &mut tx,
        auth.business_id,
        &idem_key,
        response_json,
    )
    .await
    .is_err()
    {
        tx.rollback().await.ok();
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    if tx.commit().await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    let webhook_msg = format!(
        "Transfered amount {} from {} to {}",
        txn.amount,
        txn.from_account_id.unwrap(),
        txn.to_account_id.unwrap()
    );
    enqueue_webhook_events(
        &db,
        auth.business_id,
        txn.id,
        serde_json::json!({
            "content": webhook_msg,
            "username": "Simple Transaction",
            "avatar_url": "https://www.cnet.com/a/img/resize/66624bc59682b3a133c2ee2e63e6962adbcd706b/hub/2023/01/31/c89d3764-9592-4c80-9f01-b4894a2a4716/dodo1.jpg?auto=webp&width=1200"
        }),
    ).await.ok();

    (StatusCode::CREATED, Json(txn)).into_response()
}

pub async fn list(
    State(db): State<PgPool>,
    Extension(auth): Extension<AuthContext>,
    Query(q): Query<ListTransactionsQuery>,
) -> impl IntoResponse {
    let limit = q.limit.unwrap_or(20).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);

    match list_transactions(&db, auth.business_id, limit, offset).await {
        Ok(txns) => {
            let resp: Vec<TransactionResponse> = txns.into_iter().map(Into::into).collect();
            Json(resp).into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
