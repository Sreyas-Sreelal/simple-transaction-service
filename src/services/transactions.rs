use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::models::accounts::Account;
use crate::models::transactions::AccountTransaction;

async fn lock_account(
    tx: &mut Transaction<'_, Postgres>,
    business_id: Uuid,
    account_id: Uuid,
) -> Result<Account, sqlx::Error> {
    sqlx::query_as!(
        Account,
        r#"
        SELECT id, business_id, name, balance, created_at
        FROM accounts
        WHERE id = $1 AND business_id = $2
        FOR UPDATE
        "#,
        account_id,
        business_id
    )
    .fetch_one(&mut **tx)
    .await
}

async fn update_balance(
    tx: &mut Transaction<'_, Postgres>,
    account_id: Uuid,
    new_balance: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "UPDATE accounts SET balance = $1 WHERE id = $2",
        new_balance,
        account_id
    )
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn insert_transaction(
    tx: &mut Transaction<'_, Postgres>,
    id: Uuid,
    business_id: Uuid,
    kind: &str,
    account_id: Option<Uuid>,
    from_account: Option<Uuid>,
    to_account: Option<Uuid>,
    amount: i64,
    reference: Option<String>,
) -> Result<AccountTransaction, sqlx::Error> {
    let transaction = sqlx::query_as!(
        AccountTransaction,
        r#"
        INSERT INTO transactions
        (id, business_id, type, account_id, from_account_id, to_account_id, amount, reference)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id, type, account_id, from_account_id, to_account_id, amount, reference, created_at
        "#,
        id,
        business_id,
        kind,
        account_id,
        from_account,
        to_account,
        amount,
        reference
    )
    .fetch_one(&mut **tx)
    .await?;
    Ok(transaction)
}

pub async fn credit(
    tx: &mut Transaction<'_, Postgres>,
    business_id: Uuid,
    account_id: Uuid,
    amount: i64,
    reference: Option<String>,
) -> Result<AccountTransaction, sqlx::Error> {
    let mut acc = lock_account(tx, business_id, account_id).await?;

    acc.balance += amount;
    update_balance(tx, acc.id, acc.balance).await?;

    let transaction = insert_transaction(
        tx,
        Uuid::new_v4(),
        business_id,
        "credit",
        Some(account_id),
        None,
        None,
        amount,
        reference,
    )
    .await?;

    Ok(transaction)
}

pub async fn debit(
    tx: &mut Transaction<'_, Postgres>,
    business_id: Uuid,
    account_id: Uuid,
    amount: i64,
    reference: Option<String>,
) -> Result<AccountTransaction, sqlx::Error> {
    let mut acc = lock_account(tx, business_id, account_id).await?;

    if acc.balance < amount {
        return Err(sqlx::Error::Protocol("insufficient funds".into()));
    }

    acc.balance -= amount;
    update_balance(tx, acc.id, acc.balance).await?;

    let transaction = insert_transaction(
        tx,
        Uuid::new_v4(),
        business_id,
        "debit",
        Some(account_id),
        None,
        None,
        amount,
        reference,
    )
    .await?;

    Ok(transaction)
}

pub async fn transfer(
    tx: &mut Transaction<'_, Postgres>,
    business_id: Uuid,
    from: Uuid,
    to: Uuid,
    amount: i64,
    reference: Option<String>,
) -> Result<AccountTransaction, sqlx::Error> {
    let (a, b) = if from < to { (from, to) } else { (to, from) };
    lock_account(tx, business_id, a).await?;
    lock_account(tx, business_id, b).await?;

    let mut from_acc = lock_account(tx, business_id, from).await?;
    let mut to_acc = lock_account(tx, business_id, to).await?;

    if from_acc.balance < amount {
        return Err(sqlx::Error::Protocol("insufficient funds".into()));
    }

    from_acc.balance -= amount;
    to_acc.balance += amount;

    update_balance(tx, from, from_acc.balance).await?;
    update_balance(tx, to, to_acc.balance).await?;

    let transaction = insert_transaction(
        tx,
        Uuid::new_v4(),
        business_id,
        "transfer",
        None,
        Some(from),
        Some(to),
        amount,
        reference,
    )
    .await?;

    Ok(transaction)
}

pub async fn list_transactions(
    pool: &PgPool,
    business_id: Uuid,
    limit: i64,
    offset: i64,
) -> Result<Vec<AccountTransaction>, sqlx::Error> {
    sqlx::query_as!(
        AccountTransaction,
        r#"
        SELECT
          id, type,
          account_id, from_account_id, to_account_id,
          amount, reference, created_at
        FROM transactions
        WHERE business_id = $1
        ORDER BY created_at DESC
        LIMIT $2 OFFSET $3
        "#,
        business_id,
        limit,
        offset
    )
    .fetch_all(pool)
    .await
}
