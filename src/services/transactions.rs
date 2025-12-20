use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;
use tracing::{debug, error, info, warn};

use crate::models::accounts::Account;
use crate::models::transactions::AccountTransaction;

pub enum TransactionError {
    InsufficientFunds,
    InvalidAccount,
    InvalidAmount,
    FailedTransactionEntry,
}

impl std::fmt::Display for TransactionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TransactionError::InsufficientFunds =>
                write!(f, "Account doesn't have sufficient funds"),
            TransactionError::InvalidAccount =>
                write!(f, "Invalid account id is used for transaction"),
            TransactionError::InvalidAmount =>
                write!(f, "Invalid amount is used for transaction"),
            TransactionError::FailedTransactionEntry =>
                write!(f, "Failed to process transaction"),
        }
    }
}

async fn lock_account(
    tx: &mut Transaction<'_, Postgres>,
    business_id: Uuid,
    account_id: Uuid,
) -> Result<Account, sqlx::Error> {
    debug!(
        business_id = %business_id,
        account_id = %account_id,
        "Locking account for update"
    );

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
    debug!(
        account_id = %account_id,
        new_balance,
        "Updating account balance"
    );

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
    debug!(
        business_id = %business_id,
        transaction_id = %id,
        kind,
        amount,
        "Inserting transaction record"
    );

    sqlx::query_as!(
        AccountTransaction,
        r#"
        INSERT INTO transactions
        (id, business_id, type, account_id, from_account_id, to_account_id, amount, reference)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8)
        RETURNING id, type, account_id, from_account_id, to_account_id, amount, reference, created_at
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
    .await
}

pub async fn credit(
    tx: &mut Transaction<'_, Postgres>,
    business_id: Uuid,
    account_id: Uuid,
    amount: i64,
    reference: Option<String>,
) -> Result<AccountTransaction, TransactionError> {
    info!(
        business_id = %business_id,
        account_id = %account_id,
        amount,
        "Credit transaction requested"
    );

    if amount <= 0 {
        warn!(amount, "Invalid credit amount");
        return Err(TransactionError::InvalidAmount);
    }

    let mut acc = lock_account(tx, business_id, account_id)
        .await
        .map_err(|_| {
            warn!(account_id = %account_id, "Invalid account for credit");
            TransactionError::InvalidAccount
        })?;

    acc.balance += amount;

    update_balance(tx, acc.id, acc.balance)
        .await
        .map_err(|_| {
            error!(account_id = %acc.id, "Failed to update balance during credit");
            TransactionError::FailedTransactionEntry
        })?;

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
    .await
    .map_err(|_| TransactionError::FailedTransactionEntry)?;

    info!(
        business_id = %business_id,
        transaction_id = %transaction.id,
        account_id = %account_id,
        amount,
        "Credit transaction completed"
    );

    Ok(transaction)
}

pub async fn debit(
    tx: &mut Transaction<'_, Postgres>,
    business_id: Uuid,
    account_id: Uuid,
    amount: i64,
    reference: Option<String>,
) -> Result<AccountTransaction, TransactionError> {
    info!(
        business_id = %business_id,
        account_id = %account_id,
        amount,
        "Debit transaction requested"
    );

    let mut acc = lock_account(tx, business_id, account_id)
        .await
        .map_err(|_| TransactionError::InvalidAccount)?;

    if acc.balance < amount {
        warn!(
            account_id = %account_id,
            balance = acc.balance,
            amount,
            "Insufficient funds for debit"
        );
        return Err(TransactionError::InsufficientFunds);
    }

    acc.balance -= amount;

    update_balance(tx, acc.id, acc.balance)
        .await
        .map_err(|_| TransactionError::FailedTransactionEntry)?;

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
    .await
    .map_err(|_| TransactionError::FailedTransactionEntry)?;

    info!(
        business_id = %business_id,
        transaction_id = %transaction.id,
        account_id = %account_id,
        amount,
        "Debit transaction completed"
    );

    Ok(transaction)
}

pub async fn transfer(
    tx: &mut Transaction<'_, Postgres>,
    business_id: Uuid,
    from: Uuid,
    to: Uuid,
    amount: i64,
    reference: Option<String>,
) -> Result<AccountTransaction, TransactionError> {
    info!(
        business_id = %business_id,
        from_account = %from,
        to_account = %to,
        amount,
        "Transfer transaction requested"
    );

    if amount <= 0 {
        warn!(amount, "Invalid transfer amount");
        return Err(TransactionError::InvalidAmount);
    }

    let mut from_acc = lock_account(tx, business_id, from)
        .await
        .map_err(|_| TransactionError::InvalidAccount)?;
    let mut to_acc = lock_account(tx, business_id, to)
        .await
        .map_err(|_| TransactionError::InvalidAccount)?;

    if from_acc.balance < amount {
        warn!(
            from_account = %from,
            balance = from_acc.balance,
            amount,
            "Insufficient funds for transfer"
        );
        return Err(TransactionError::InsufficientFunds);
    }

    from_acc.balance -= amount;
    to_acc.balance += amount;

    update_balance(tx, from, from_acc.balance)
        .await
        .map_err(|_| TransactionError::FailedTransactionEntry)?;
    update_balance(tx, to, to_acc.balance)
        .await
        .map_err(|_| TransactionError::FailedTransactionEntry)?;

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
    .await
    .map_err(|_| TransactionError::FailedTransactionEntry)?;

    info!(
        business_id = %business_id,
        transaction_id = %transaction.id,
        from_account = %from,
        to_account = %to,
        amount,
        "Transfer transaction completed"
    );

    Ok(transaction)
}

pub async fn list_transactions(
    pool: &PgPool,
    business_id: Uuid,
    limit: i64,
    offset: i64,
) -> Result<Vec<AccountTransaction>, sqlx::Error> {
    debug!(
        business_id = %business_id,
        limit,
        offset,
        "Listing transactions"
    );

    let txns = sqlx::query_as!(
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
    .await?;

    info!(
        business_id = %business_id,
        count = txns.len(),
        "Transactions listed"
    );

    Ok(txns)
}
