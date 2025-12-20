use axum::{
    Extension, body::Body, extract::State, http::{Request, StatusCode}, middleware::Next, response::{IntoResponse, Response}
};
use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::sync::Mutex;
use crate::auth::AuthContext;

#[derive(Clone)]
pub struct RateLimiter {
    inner: Arc<Mutex<HashMap<uuid::Uuid, Bucket>>>,
    limit: u32,
    window: Duration,
}

struct Bucket {
    count: u32,
    reset_at: Instant,
}

impl RateLimiter {
    pub fn new(limit: u32, window: Duration) -> Self {
        Self {
            inner: Arc::new(Mutex::new(HashMap::new())),
            limit,
            window,
        }
    }
}

pub async fn rate_limit(
    State(limiter): State<RateLimiter>,
    Extension(auth): Extension<AuthContext>,
    req: Request<Body>,
    next: Next,
) -> Response {
    let mut map = limiter.inner.lock().await;
    let now = Instant::now();
    let bucket = map.entry(auth.business_id).or_insert(Bucket {
        count: 0,
        reset_at: now + limiter.window,
    });

    if now > bucket.reset_at {
        bucket.count = 0;
        bucket.reset_at = now + limiter.window;
    }

    
    if bucket.count >= limiter.limit {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }

    bucket.count += 1;
    drop(map);
    next.run(req).await
}