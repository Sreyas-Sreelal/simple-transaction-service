use std::time::Duration;
use axum::{
    Router, middleware,
    routing::{delete, get, post},
};
use sqlx::PgPool;
use utoipa::OpenApi;
use utoipa_swagger_ui::SwaggerUi;

use crate::{middleware::{rate_limit::{RateLimiter, rate_limit}, require_api_key::require_api_key}, models};
use crate::routes;

#[derive(OpenApi)]
#[openapi(
    paths(
        routes::business::create,
        routes::business::get,

        routes::accounts::create,
        routes::accounts::get,
        routes::accounts::list,

        routes::transactions::credit,
        routes::transactions::debit,
        routes::transactions::transfer,
        routes::transactions::list,

        routes::webhooks::create,
        routes::webhooks::list,
        routes::webhooks::delete,
    ),
    components(
        schemas(
            routes::accounts::AccountCreateRequest,
            routes::accounts::AccountCreateResponse,
            routes::accounts::ListAccountsQuery,
            routes::accounts::AccountQuery,

            routes::business::CreateRequest,
            routes::business::CreateResponse,

            routes::transactions::CreditRequest,
            routes::transactions::DebitRequest,
            routes::transactions::TransferRequest,
            routes::transactions::ListTransactionsQuery,
            routes::transactions::TransactionDetailResponse,

            models::webhooks::CreateWebhookRequest
        )
    )
)]
pub struct ApiDoc;


pub fn router(db: PgPool) -> Router {
    let rate_limiter = RateLimiter::new(60, Duration::from_secs(60));

    let protected_routes = Router::new()
        .route("/protected", get(routes::health::check))
        .route("/business/get", get(routes::business::get))
        .route("/business/account", post(routes::accounts::create))
        .route("/business/account", get(routes::accounts::get))
        .route("/business/account/list", get(routes::accounts::list))
        .route("/transactions/credit", post(routes::transactions::credit))
        .route("/transactions/debit", post(routes::transactions::debit))
        .route(
            "/transactions/transfer",
            post(routes::transactions::transfer),
        )
        .route("/transactions/list", get(routes::transactions::list))
        .route("/webhooks", post(routes::webhooks::create))
        .route("/webhooks", get(routes::webhooks::list))
        .route("/webhooks/{id}", delete(routes::webhooks::delete))
        .layer(middleware::from_fn_with_state(rate_limiter.clone(),rate_limit))
        .layer(middleware::from_fn_with_state(db.clone(), require_api_key))
        .with_state(db.clone());

    let public_routes = Router::new()
        .route("/create_business", post(routes::business::create))
        .with_state(db);
        
    Router::new().merge(protected_routes).merge(public_routes).merge(SwaggerUi::new("/swagger-ui")
        .url("/api-docs/openapi.json", ApiDoc::openapi()))
}
