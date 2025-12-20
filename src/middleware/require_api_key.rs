use argon2::password_hash::PasswordHash;
use argon2::{Argon2, PasswordVerifier};
use axum::body::Body;
use axum::{
    extract::State,
    http::{Request, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sqlx::PgPool;

use crate::{auth::AuthContext, auth::api_key};

pub async fn require_api_key(
    State(db): State<PgPool>,
    mut req: Request<Body>,
    next: Next,
) -> Response {
    let auth = req
        .headers()
        .get("Authorization")
        .and_then(|h| h.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "));

    let key = match auth {
        Some(k) => k,
        None => return StatusCode::UNAUTHORIZED.into_response(),
    };

    let prefix = &key[..16.min(key.len())];

    let candidates = match api_key::find_by_prefix(&db, prefix).await {
        Ok(c) => c,
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };

    for candidate in candidates {
        let parsed = PasswordHash::new(&candidate.key_hash).unwrap();
        if Argon2::default()
            .verify_password(key.as_bytes(), &parsed)
            .is_ok()
        {
            req.extensions_mut().insert(AuthContext {
                business_id: candidate.business_id,
            });

            return next.run(req).await;
        }
    }

    StatusCode::UNAUTHORIZED.into_response()
}
