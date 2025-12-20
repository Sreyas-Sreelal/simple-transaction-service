use crate::{
    auth::AuthContext,
    models::accounts::Account,
    services,
};
use axum::{
    Extension, Json,
    extract::{Query, State},
    http, response::IntoResponse,
};
use reqwest::StatusCode;
use sqlx::PgPool;
use time::format_description;
use uuid::Uuid;

#[derive(serde::Serialize, utoipa::ToSchema)]
pub struct AccountCreateResponse {
    id: Uuid,
    name: String,
    created_at: String,
    business_id: Uuid,
    balance: i64,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct AccountCreateRequest {
    name: String,
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct ListAccountsQuery {
    offset: Option<i64>,
    limit: Option<i64>,
}

impl From<Account> for AccountCreateResponse {
    fn from(value: Account) -> Self {
        Self {
            id: value.id,
            name: value.name,
            created_at: value
                .created_at
                .format(&format_description::well_known::Rfc3339)
                .unwrap(),
            business_id: value.business_id,
            balance: value.balance,
        }
    }
}

#[derive(serde::Deserialize, utoipa::ToSchema)]
pub struct AccountQuery {
    account_id: Uuid,
}

#[utoipa::path(
    post,
    path = "/business/account",
    request_body = AccountCreateRequest,
    responses(
        (status = 200, description = "Account created", body = AccountCreateResponse),
        (status = 500, description = "Internal Server Error")
    )
)]
pub async fn create(
    Extension(auth): Extension<AuthContext>,
    State(db): State<PgPool>,
    Json(request): Json<AccountCreateRequest>,
) -> Result<Json<AccountCreateResponse>, http::StatusCode> {
    let account = services::accounts::create_account(db, &request.name, auth.business_id)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(account.into()))
}

#[utoipa::path(
    get,
    path = "/business/account",
    params(
        ("account_id" = Uuid, Query, description = "Account ID")
    ),
    responses(
        (status = 200, description = "Account details", body = AccountCreateResponse),
        (status = 500, description = "Internal Server Error")
    )
)]
pub async fn get(
    Extension(auth): Extension<AuthContext>,
    State(db): State<PgPool>,
    Query(request): Query<AccountQuery>,
) -> Result<Json<AccountCreateResponse>, http::StatusCode> {
    let account = services::accounts::get_account(&db, auth.business_id, request.account_id)
        .await
        .map_err(|_| axum::http::StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(account.into()))
}

#[utoipa::path(
    get,
    path = "/business/account/list",
    params(
        ("limit" = Option<i64>, Query, description = "Limit"),
        ("offset" = Option<i64>, Query, description = "Offset")
    ),
    responses(
        (status = 200, description = "List accounts", body = [AccountCreateResponse]),
        (status = 500, description = "Internal Server Error")
    )
)]
pub async fn list(
    State(db): State<PgPool>,
    Extension(auth): Extension<AuthContext>,
    Query(q): Query<ListAccountsQuery>,
) -> impl IntoResponse {
    let limit = q.limit.unwrap_or(20).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);

    match services::accounts::list_accounts(&db, auth.business_id, limit, offset).await {
        Ok(txns) => {
            let resp: Vec<AccountCreateResponse> = txns.into_iter().map(Into::into).collect();
            Json(resp).into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}
