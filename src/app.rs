use axum::{
    Router, middleware,
    routing::{delete, get, post},
};
use sqlx::PgPool;

use crate::middleware::require_api_key::require_api_key;
use crate::routes;

pub fn router(db: PgPool) -> Router {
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
        .layer(middleware::from_fn_with_state(db.clone(), require_api_key))
        .with_state(db.clone());

    let public_routes = Router::new()
        .route("/create_business", post(routes::business::create))
        .with_state(db);

    Router::new().merge(protected_routes).merge(public_routes)
}
