use sqlx::PgPool;
use uuid::Uuid;

use crate::models::accounts::Account;

pub async fn create_account(
    db: PgPool,
    name: &str,
    business_id: Uuid,
) -> Result<Account, Box<dyn std::error::Error>> {
    let account = sqlx::query_as!(
        Account,
        "INSERT INTO accounts(id,business_id,name) VALUES($1,$2,$3) RETURNING id, business_id, name, balance, created_at",
        Uuid::new_v4(),
        business_id,
        name
    ).fetch_one(&db).await?;
    Ok(account)
}

pub async fn get_account(
    db: PgPool,
    business_id: Uuid,
    account_id: Uuid,
) -> Result<Account, Box<dyn std::error::Error>> {
    let account = sqlx::query_as!(
        Account,
        "SELECT id, business_id, name, balance, created_at FROM Accounts WHERE id=$1 AND business_id=$2",
        account_id,
        business_id,
    ).fetch_one(&db).await?;
    Ok(account)
}
