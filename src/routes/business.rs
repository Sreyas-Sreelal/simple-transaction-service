use axum::{Extension, Json, extract::State};
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use uuid::Uuid;
use utoipa::ToSchema;

use crate::{
    auth::AuthContext,
    auth::api_key::{generate_api_key, hash_api_key},
    services::business::{create_business, insert_api_key},
};

#[derive(Deserialize, ToSchema)]
pub struct CreateRequest {
    name: String,
}

#[derive(Serialize, ToSchema)]
pub struct CreateResponse {
    business_id: Uuid,
    api_key: String,
}

#[utoipa::path(
    post,
    path = "/create_business",
    request_body = CreateRequest,
    responses(
        (status = 200, description = "Business created", body = CreateResponse),
        (status = 500, description = "Internal Server Error")
    )
)]
pub async fn create(
    State(db): State<PgPool>,
    Json(request): Json<CreateRequest>,
) -> Result<Json<CreateResponse>, axum::http::StatusCode> {
    let business_id = create_business(&db, &request.name)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    let (api_key, prefix) = generate_api_key();
    let hashed_key = hash_api_key(&api_key);
    insert_api_key(&db, business_id, &prefix, &hashed_key)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(CreateResponse {
        business_id,
        api_key,
    }))
}

#[utoipa::path(
    get,
    path = "/business/get",
    responses(
        (status = 200, description = "Get business id", body = String)
    )
)]
pub async fn get(Extension(auth): Extension<AuthContext>) -> String {
    auth.business_id.to_string()
}
