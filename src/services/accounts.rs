use sqlx::PgPool;
use uuid::Uuid;
use tracing::{debug, error, info, warn};

use crate::models::accounts::Account;

pub async fn create_account(
    db: PgPool,
    name: &str,
    business_id: Uuid,
) -> Result<Account, Box<dyn std::error::Error + Send + Sync>> {
    info!(
        business_id = %business_id,
        account_name = %name,
        "Creating account"
    );

    let result = sqlx::query_as!(
        Account,
        r#"
        INSERT INTO accounts(id, business_id, name)
        VALUES ($1, $2, $3)
        RETURNING id, business_id, name, balance, created_at
        "#,
        Uuid::new_v4(),
        business_id,
        name
    )
    .fetch_one(&db)
    .await;

    match result {
        Ok(account) => {
            info!(
                business_id = %business_id,
                account_id = %account.id,
                "Account created successfully"
            );
            Ok(account)
        }
        Err(err) => {
            error!(
                business_id = %business_id,
                error = %err,
                "Failed to create account"
            );
            Err(Box::new(err))
        }
    }
}

pub async fn get_account(
    db: &PgPool,
    business_id: Uuid,
    account_id: Uuid,
) -> Result<Account, Box<dyn std::error::Error + Send + Sync>> {
    debug!(
        business_id = %business_id,
        account_id = %account_id,
        "Fetching account"
    );

    let result = sqlx::query_as!(
        Account,
        r#"
        SELECT id, business_id, name, balance, created_at
        FROM accounts
        WHERE id = $1 AND business_id = $2
        "#,
        account_id,
        business_id,
    )
    .fetch_one(db)
    .await;

    match result {
        Ok(account) => {
            debug!(
                business_id = %business_id,
                account_id = %account.id,
                "Account fetched"
            );
            Ok(account)
        }
        Err(sqlx::Error::RowNotFound) => {
            warn!(
                business_id = %business_id,
                account_id = %account_id,
                "Account not found"
            );
            Err("Account not found".into())
        }
        Err(err) => {
            error!(
                business_id = %business_id,
                account_id = %account_id,
                error = %err,
                "Failed to fetch account"
            );
            Err(Box::new(err))
        }
    }
}

pub async fn list_accounts(
    pool: &PgPool,
    business_id: Uuid,
    limit: i64,
    offset: i64,
) -> Result<Vec<Account>, sqlx::Error> {
    debug!(
        business_id = %business_id,
        limit,
        offset,
        "Listing accounts"
    );

    let result = sqlx::query_as!(
        Account,
        r#"
        SELECT id, business_id, name, balance, created_at
        FROM accounts
        WHERE business_id = $1
        ORDER BY created_at DESC
        LIMIT $2 OFFSET $3
        "#,
        business_id,
        limit,
        offset
    )
    .fetch_all(pool)
    .await;

    match &result {
        Ok(accounts) => {
            info!(
                business_id = %business_id,
                count = accounts.len(),
                "Accounts listed"
            );
        }
        Err(err) => {
            error!(
                business_id = %business_id,
                error = %err,
                "Failed to list accounts"
            );
        }
    }

    result
}
