use uuid::Uuid;

#[derive(Clone)]
pub struct AuthContext {
    pub business_id: Uuid,
}

pub mod api_key;
pub mod idempotency_key;
