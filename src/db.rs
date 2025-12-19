use sqlx::{PgPool, postgres::PgPoolOptions};

pub async fn connect() -> PgPool {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(&std::env::var("DATABASE_URL").expect("DATABASE_URL missing"))
        .await
        .expect("DB connection failed")
}
