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
    services,
    webhook_worker::enqueue_webhook_events,
};

#[derive(serde::Deserialize, serde::Serialize, utoipa::ToSchema)]
pub struct CreditRequest {
    pub account_id: Uuid,
    pub amount: i64,
    pub reference: Option<String>,
}

#[derive(serde::Deserialize, serde::Serialize, utoipa::ToSchema)]
pub struct DebitRequest {
    pub account_id: Uuid,
    pub amount: i64,
    pub reference: Option<String>,
}

#[derive(serde::Deserialize, serde::Serialize, utoipa::ToSchema)]
pub struct TransferRequest {
    pub from_account_id: Uuid,
    pub to_account_id: Uuid,
    pub amount: i64,
    pub reference: Option<String>,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct ListTransactionsQuery {
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
struct TransactionApiResponse<T> {
    status: &'static str,
    data: Option<T>,
    message: Option<String>,
}

impl<T> TransactionApiResponse<T> {
    fn success(data: T) -> Self {
        Self {
            status: "success",
            data: Some(data),
            message: None,
        }
    }

    fn error(msg: &str) -> Self {
        Self {
            status: "error",
            data: None,
            message: Some(msg.into()),
        }
    }
}

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct TransactionDetailResponse {
    pub id: Uuid,
    pub r#type: String,
    pub account_id: Option<Uuid>,
    pub from_account_id: Option<Uuid>,
    pub to_account_id: Option<Uuid>,
    pub amount: i64,
    pub reference: Option<String>,
    pub created_at: String,
}

impl From<AccountTransaction> for TransactionDetailResponse {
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

macro_rules! transaction_endpoint {
    ($func_name:ident, $req_type:ty, $service_fn:expr, $path_str:expr, $webhook:expr) => {
        #[utoipa::path(
            post,
            path = $path_str,
            request_body = $req_type,
            responses(
                (status = 201, description = "Transaction successful", body = TransactionDetailResponse),
                (status = 400, description = "Bad request"),
                (status = 500, description = "Internal server error")
            )
        )]
        pub async fn $func_name(
            State(db): State<PgPool>,
            Extension(auth): Extension<AuthContext>,
            IdempotencyKeyHeader(idem_key): IdempotencyKeyHeader,
            Json(req): Json<$req_type>,
        ) -> impl IntoResponse {
            let mut tx = match db.begin().await {
                Ok(tx) => tx,
                Err(_) => {
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(TransactionApiResponse::<()>::error(
                            "Failed to begin transaction",
                        )),
                    )
                        .into_response()
                }
            };

            let body = serde_json::to_string(&req).unwrap_or_default();
            let request_hash = idempotency_key::request_hash("POST", $path_str, &body);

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
                    return Json(TransactionApiResponse::success(resp)).into_response();
                }
                Ok(IdempotencyOutcome::InProgress) => {
                    tx.rollback().await.ok();
                    return (
                        StatusCode::CONFLICT,
                        Json(TransactionApiResponse::<()>::error(
                            "Request already in progress",
                        )),
                    )
                        .into_response();
                }
                Ok(IdempotencyOutcome::Conflict) => {
                    tx.rollback().await.ok();
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(TransactionApiResponse::<()>::error(
                            "Idempotency key conflict",
                        )),
                    )
                        .into_response();
                }
                Ok(IdempotencyOutcome::Acquired) => {}
                Err(_) => {
                    tx.rollback().await.ok();
                    return (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(TransactionApiResponse::<()>::error(
                            "Failed to acquire idempotency key",
                        )),
                    )
                        .into_response();
                }
            }

            let txn = match ($service_fn)(&mut tx, auth.business_id, req).await {
                Ok(t) => t,
                Err(err) => {
                    tx.rollback().await.ok();
                    return (
                        StatusCode::BAD_REQUEST,
                        Json(TransactionApiResponse::<()>::error(&err.to_string())),
                    )
                        .into_response();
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
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(TransactionApiResponse::<()>::error(
                        "Failed to complete idempotency key",
                    )),
                )
                    .into_response();
            }

            if tx.commit().await.is_err() {
                return (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(TransactionApiResponse::<()>::error(
                        "Failed to commit transaction",
                    )),
                )
                    .into_response();
            }

            $webhook(&db, auth.business_id, &txn).await;

            (
                StatusCode::CREATED,
                Json(TransactionApiResponse::success(txn)),
            )
                .into_response()
        }
    };
}

async fn credit_webhook(db: &PgPool, business_id: Uuid, txn: &AccountTransaction) {
    if let Ok(account) =
        services::accounts::get_account(db, business_id, txn.account_id.unwrap()).await
    {
        let msg = format!(
            "Credited `{}` to account **{}({})**",
            txn.amount,
            account.name,
            txn.account_id.unwrap(),
        );

        enqueue_webhook_events(
            db,
            business_id,
            txn.id,
            serde_json::json!({
                "content": msg,
                "username": "Simple Transaction",
                "avatar_url": "https://www.cnet.com/a/img/resize/66624bc59682b3a133c2ee2e63e6962adbcd706b/hub/2023/01/31/c89d3764-9592-4c80-9f01-b4894a2a4716/dodo1.jpg?auto=webp&width=1200"
            }),
        ).await.ok();
    } else {
        dbg!("Failed to prepare webhook payload for credit transaction");
    }
}

async fn debit_webhook(db: &PgPool, business_id: Uuid, txn: &AccountTransaction) {
    if let Ok(account) =
        services::accounts::get_account(db, business_id, txn.account_id.unwrap()).await
    {
        let msg = format!(
            "Debited `{}` from account **{}({})**",
            txn.amount,
            account.name,
            txn.account_id.unwrap(),
        );

        enqueue_webhook_events(
            db,
            business_id,
            txn.id,
            serde_json::json!({
                "content": msg,
                "username": "Simple Transaction",
                "avatar_url": "https://www.cnet.com/a/img/resize/66624bc59682b3a133c2ee2e63e6962adbcd706b/hub/2023/01/31/c89d3764-9592-4c80-9f01-b4894a2a4716/dodo1.jpg?auto=webp&width=1200"
            }),
        ).await.ok();
    } else {
        dbg!("Failed to prepare webhook payload for debit transaction");
    }
}

async fn transfer_webhook(db: &PgPool, business_id: Uuid, txn: &AccountTransaction) {
    if let (Ok(from_account), Ok(to_account)) = (
        services::accounts::get_account(db, business_id, txn.from_account_id.unwrap()).await,
        services::accounts::get_account(db, business_id, txn.to_account_id.unwrap()).await,
    ) {
        let msg = format!(
            "Transferred `{}` from **{}({})** to **{}({})**",
            txn.amount,
            from_account.name,
            txn.from_account_id.unwrap(),
            to_account.name,
            txn.to_account_id.unwrap()
        );

        enqueue_webhook_events(
            db,
            business_id,
            txn.id,
            serde_json::json!({
                "content": msg,
                "username": "Simple Transaction",
                "avatar_url": "https://www.cnet.com/a/img/resize/66624bc59682b3a133c2ee2e63e6962adbcd706b/hub/2023/01/31/c89d3764-9592-4c80-9f01-b4894a2a4716/dodo1.jpg?auto=webp&width=1200"
            }),
        ).await.ok();
    } else {
        dbg!("Failed to prepare webhook payload for transfer transaction");
    }
}

transaction_endpoint!(
    credit,
    CreditRequest,
    |tx, business_id, req: CreditRequest| async move {
        services::transactions::credit(
            tx,
            business_id,
            req.account_id,
            req.amount,
            req.reference.clone(),
        )
        .await
    },
    "/transactions/credit",
    credit_webhook
);

transaction_endpoint!(
    debit,
    DebitRequest,
    |tx, business_id, req: DebitRequest| async move {
        services::transactions::debit(tx, business_id, req.account_id, req.amount, req.reference)
            .await
    },
    "/transactions/debit",
    debit_webhook
);

transaction_endpoint!(
    transfer,
    TransferRequest,
    |tx, business_id, req: TransferRequest| async move {
        services::transactions::transfer(
            tx,
            business_id,
            req.from_account_id,
            req.to_account_id,
            req.amount,
            req.reference,
        )
        .await
    },
    "/transactions/transfer",
    transfer_webhook
);

#[utoipa::path(
    get,
    path = "/transactions/list",
    params(
        ("limit" = Option<i64>, Query),
        ("offset" = Option<i64>, Query)
    ),
    responses(
        (status = 200, body = [TransactionDetailResponse]),
        (status = 500)
    )
)]
pub async fn list(
    State(db): State<PgPool>,
    Extension(auth): Extension<AuthContext>,
    Query(q): Query<ListTransactionsQuery>,
) -> impl IntoResponse {
    let limit = q.limit.unwrap_or(20).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);

    match services::transactions::list_transactions(&db, auth.business_id, limit, offset).await {
        Ok(txns) => {
            let resp: Vec<TransactionDetailResponse> = txns.into_iter().map(Into::into).collect();
            Json(resp).into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
