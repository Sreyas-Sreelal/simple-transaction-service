mod app;
mod auth;
mod db;
mod middleware;
mod models;
mod routes;
mod services;
mod webhook_worker;
use dotenvy::dotenv;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    dotenv().ok();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();
    let db = db::connect().await;
    sqlx::migrate!().run(&db).await?;
    tokio::spawn(webhook_worker::webhook_worker(db.clone()));
    let app = app::router(db);
    let listener = tokio::net::TcpListener::bind("0.0.0.0:8000").await.unwrap();
    axum::serve(listener, app).await?;
    Ok(())
}
