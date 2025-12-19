use crate::auth::AuthContext;
use crate::models::webhooks::CreateWebhookRequest;
use crate::services::webhooks;
use axum::{
    extract::{Extension, Json, Path, State},
    http::StatusCode,
    response::IntoResponse,
};
use sqlx::PgPool;
use uuid::Uuid;

pub async fn create(
    State(db): State<PgPool>,
    Extension(auth): Extension<AuthContext>,
    Json(req): Json<CreateWebhookRequest>,
) -> impl IntoResponse {
    match webhooks::create_webhook(&db, auth.business_id, req).await {
        Ok(webhook) => (StatusCode::CREATED, Json(webhook)).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub async fn list(
    State(db): State<PgPool>,
    Extension(auth): Extension<AuthContext>,
) -> impl IntoResponse {
    match webhooks::list_webhooks(&db, auth.business_id).await {
        Ok(webhooks) => (StatusCode::OK, Json(webhooks)).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

pub async fn delete(
    State(db): State<PgPool>,
    Extension(auth): Extension<AuthContext>,
    Path(webhook_id): Path<Uuid>,
) -> impl IntoResponse {
    match webhooks::delete_webhook(&db, auth.business_id, webhook_id).await {
        Ok(_) => StatusCode::NO_CONTENT.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
