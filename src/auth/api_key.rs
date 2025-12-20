use crate::models::api_key::ApiKey;
use argon2::password_hash::{SaltString, rand_core::OsRng as ArgonOsRng};
use argon2::{Argon2, PasswordHasher};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::TryRngCore;
use rand::rngs::OsRng;
use sqlx::PgPool;

pub fn generate_api_key() -> (String, String) {
    let mut bytes = [0u8; 32];
    OsRng.try_fill_bytes(&mut bytes).unwrap();

    let random = URL_SAFE_NO_PAD.encode(bytes);
    let key = format!("sk_live_{}", random);
    let prefix = key[..16].to_string();

    (key, prefix)
}

pub fn hash_api_key(key: &str) -> String {
    let salt = SaltString::generate(&mut ArgonOsRng);
    Argon2::default()
        .hash_password(key.as_bytes(), &salt)
        .unwrap()
        .to_string()
}

pub async fn find_by_prefix(db: &PgPool, prefix: &str) -> sqlx::Result<Vec<ApiKey>> {
    sqlx::query_as!(
        ApiKey,
        r#"
        SELECT business_id, key_hash
        FROM api_keys
        WHERE key_prefix = $1 AND revoked = false
        "#,
        prefix
    )
    .fetch_all(db)
    .await
}
