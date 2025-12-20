# Simple Transaction Service – Design Document

## 1. Overview

The **Simple Transaction Service** is a backend system designed to manage businesses, their accounts, and financial transactions (credit, debit, and transfers) in a consistent and auditable manner. The service also supports outbound webhooks to notify external systems of relevant events.

The API follows RESTful principles and is described using **OpenAPI 3.1.0**. It is intended to be used by external clients (business platforms, internal services, or admin dashboards) via authenticated HTTP requests.

This document explains the system design, domain model, API structure, and key behavioral guarantees inferred from the OpenAPI specification.

---

## 2. Goals and Non‑Goals

### 2.1 Goals

The primary goals of the system are:

* Provide a minimal and predictable API for managing financial accounts.
* Ensure correctness and traceability of transactions.
* Support multiple businesses in a multi‑tenant manner.
* Allow external systems to react to events using webhooks.
* Keep the domain model intentionally simple and explicit.

### 2.2 Non‑Goals

The following are intentionally out of scope:

* Currency conversion or multi‑currency handling.
* Complex accounting rules (e.g., double‑entry ledgers).
* Fraud detection or compliance workflows.
* User authentication / identity management (assumed external).

---

## 3. High‑Level Architecture

The service is implemented as a **single Axum-based Rust application**, structured into clear modules that map closely to domain boundaries.

### 3.1 Runtime and Entry Point

The application entry point is `main.rs`:

* Loads environment variables using `dotenvy`.
* Initializes structured logging via `tracing_subscriber`.
* Establishes a Postgres connection pool using `sqlx`.
* Runs database migrations on startup.
* Spawns a background webhook worker.
* Starts an Axum HTTP server on port `8000`.

This design ensures that schema migrations and background workers are consistently started alongside the API.

### 3.2 Module Layout

The codebase is organized as follows:

* `app`: HTTP router construction and OpenAPI wiring.
* `auth`: API key authentication primitives.
* `db`: Database connection and helpers.
* `middleware`: Axum middleware (API key enforcement, rate limiting).
* `models`: Core domain models and shared DTOs.
* `routes`: HTTP handlers grouped by domain (business, accounts, transactions, webhooks).
* `services`: Domain logic and transactional operations.
* `webhook_worker`: Asynchronous webhook delivery loop.

This separation enforces a clean boundary between HTTP concerns and business logic.

### 3.3 Routing and Middleware

Routing is defined in `app.rs` and split into:

* **Public routes**: Business creation (`/create_business`).
* **Protected routes**: All business-scoped APIs, guarded by API key middleware.

API authentication is enforced using an Axum middleware (`require_api_key`) applied at the router level, ensuring:

* Authentication is centralized.
* Individual handlers remain focused on business logic.

### 3.4 API Documentation

The API schema is generated at compile time using `utoipa` and served via Swagger UI at `/swagger-ui`.

This guarantees that API documentation remains consistent with the actual handler signatures.

---

## 4. Core Domain Concepts

### 4.1 Business

A **Business** represents a tenant in the system.

Key characteristics:

* Identified by a globally unique `business_id` (UUID).
* Created via the `/create_business` endpoint.
* Issued an `api_key` used for authenticating subsequent requests.

A business owns:

* One or more accounts.
* Zero or more webhooks.

---

### 4.2 Account

An **Account** represents a balance holder under a business.

#### Attributes

* `id` (UUID): Unique identifier of the account.
* `business_id` (UUID): Owner business.
* `name` (string): Human‑readable account name.
* `balance` (int64): Current account balance.
* `created_at` (string): Account creation timestamp.

#### Behavior

* Accounts are created explicitly via the API.
* Account balance changes only through transactions.
* Negative balances are not explicitly defined in the spec and should be validated at the domain layer.

---

### 4.3 Transaction

A **Transaction** records a financial operation affecting one or more accounts.

#### Supported Types

* **Credit**: Adds funds to an account.
* **Debit**: Removes funds from an account.
* **Transfer**: Moves funds from one account to another.

#### Common Attributes

* `id` (UUID): Unique transaction identifier.
* `type` (string): Transaction type (`credit`, `debit`, `transfer`).
* `amount` (int64): Transaction amount.
* `created_at` (string): Timestamp of execution.
* `reference` (nullable string): Optional external reference.

#### Account Relationships

* Credit/Debit:

  * `account_id`
* Transfer:

  * `from_account_id`
  * `to_account_id`

Transactions are immutable once created and serve as the audit log for balance changes.

---

### 4.4 Webhook

A **Webhook** represents a subscription to system events.

#### Attributes

* `id` (UUID): Webhook identifier.
* `url` (string): Destination URL.

#### Behavior

* Webhooks are owned by a business.
* They are triggered on relevant events (e.g., transaction creation).
* Delivery is expected to be best‑effort and asynchronous.

---

## 5. API Design

### 5.1 Business APIs

#### Create Business

`POST /create_business`

Creates a new business and returns credentials.

* Input: Business name.
* Output: `business_id` and `api_key`.

This endpoint acts as the onboarding entry point.

#### Get Business

`GET /business/get`

Returns the current business identifier associated with the request context.

---

### 5.2 Account APIs

#### Create Account

`POST /business/account`

Creates a new account under the authenticated business.

#### Get Account

`GET /business/account?account_id=UUID`

Fetches account details by ID.

#### List Accounts

`GET /business/account/list`

Returns a paginated list of accounts.

* Supports `limit` and `offset` for pagination.

---

### 5.3 Transaction APIs

#### Credit Account

`POST /transactions/credit`

Credits funds to an account.

* Increases account balance.
* Creates a transaction record.

#### Debit Account

`POST /transactions/debit`

Debits funds from an account.

* Decreases account balance.
* Should validate sufficient funds.

#### Transfer Funds

`POST /transactions/transfer`

Transfers funds between two accounts.

* Atomic operation.
* Debit and credit must succeed together.

#### List Transactions

`GET /transactions/list`

Returns a paginated list of transactions for the business.

---

### 5.4 Webhook APIs

#### Create Webhook

`POST /webhooks`

Registers a new webhook endpoint.

#### List Webhooks

`GET /webhooks`

Lists all registered webhooks.

#### Delete Webhook

`DELETE /webhooks/{id}`

Removes an existing webhook.

---

## 6. Error Handling

The API uses standard HTTP status codes:

* `200` / `201`: Successful operation.
* `204`: Successful deletion with no body.
* `400`: Invalid request or domain validation failure.
* `500`: Internal server error.

Error response bodies are not specified and should be standardized consistently across endpoints.

---

## 7. Consistency and Atomicity

* Account balance updates and transaction creation must be atomic.
* Transfer operations must ensure both sides are committed or rolled back together.
* Idempotency is not explicitly defined but may be implemented at the transaction layer.

---

## 8. Security Considerations

* All business‑scoped endpoints assume authentication via API key.
* API keys must be treated as secrets and never logged.
* Webhook URLs should be validated to prevent SSRF.
* Rate limiting is recommended at the gateway layer.

---

## 9. Extensibility

The current design allows future extensions such as:

* Transaction status tracking.
* Webhook event filtering.
* Idempotency keys for transaction APIs.
* Soft deletion and archival.

The domain model is intentionally minimal to support incremental evolution.

---

## 10. Database Schema Design

This section documents the **actual database schema** used by the service. The schema is designed to support strong consistency for balances, idempotent APIs, and reliable webhook delivery.

PostgreSQL is used as the relational datastore.

### 10.1 businesses

```sql
CREATE TABLE businesses (
  id UUID PRIMARY KEY NOT NULL,
  name TEXT NOT NULL
);
```

Represents a tenant in the system.

---

### 10.2 api_keys

```sql
CREATE TABLE api_keys (
  id UUID PRIMARY KEY NOT NULL,
  business_id UUID NOT NULL REFERENCES businesses(id),
  key_prefix TEXT NOT NULL,
  key_hash TEXT NOT NULL,
  revoked BOOLEAN DEFAULT false,
  created_at TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_api_keys_prefix ON api_keys(key_prefix);
```

API keys are split into a short **prefix** (used for lookup) and a **hashed secret** (never stored in plaintext). This allows efficient authentication while maintaining security.

---

### 10.3 accounts

```sql
CREATE TABLE accounts (
  id UUID PRIMARY KEY NOT NULL,
  business_id UUID NOT NULL REFERENCES businesses(id),
  name TEXT NOT NULL,
  balance BIGINT NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

* Balances are stored as integers to avoid floating-point errors.
* Balance mutations only occur inside database transactions.

---

### 10.4 transactions

```sql
CREATE TABLE transactions (
  id UUID PRIMARY KEY,
  business_id UUID NOT NULL REFERENCES businesses(id),

  type TEXT NOT NULL CHECK (type IN ('credit', 'debit', 'transfer')),

  account_id UUID REFERENCES accounts(id),
  from_account_id UUID REFERENCES accounts(id),
  to_account_id UUID REFERENCES accounts(id),

  amount BIGINT NOT NULL CHECK (amount > 0),
  reference TEXT,

  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_transactions_business_created
ON transactions (business_id, created_at DESC);
```

Transaction rows are immutable audit records.

Invariants enforced at the application layer:

* For `credit` and `debit`, `account_id` is set.
* For `transfer`, both `from_account_id` and `to_account_id` are set.

---

### 10.5 idempotency_keys

```sql
CREATE TABLE idempotency_keys (
  id UUID PRIMARY KEY,
  business_id UUID NOT NULL,
  key TEXT NOT NULL,

  request_hash TEXT NOT NULL,
  response JSONB,

  status TEXT NOT NULL CHECK (status IN ('in_progress', 'completed')),

  created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
  updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),

  UNIQUE (business_id, key)
);
```

This table guarantees **exactly-once semantics** for retryable transaction APIs.

* Requests with the same idempotency key return the original response.
* `in_progress` prevents concurrent duplicate execution.

---

### 10.6 webhook_endpoints

```sql
CREATE TABLE webhook_endpoints (
  id UUID PRIMARY KEY,
  business_id UUID NOT NULL REFERENCES businesses(id),
  url TEXT NOT NULL,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
```

Stores registered webhook destinations per business.

---

### 10.7 webhook_events

```sql
CREATE TABLE webhook_events (
  id UUID PRIMARY KEY,
  business_id UUID NOT NULL REFERENCES businesses(id),
  transaction_id UUID NOT NULL REFERENCES transactions(id),
  webhook_id UUID NOT NULL REFERENCES webhook_endpoints(id),
  payload JSONB NOT NULL,
  status TEXT NOT NULL DEFAULT 'pending',
  attempt_count INT NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_webhook_events_pending
ON webhook_events (status, attempt_count);
```

Webhook events are persisted to guarantee delivery attempts.

* Background workers poll pending events.
* Failed deliveries are retried with backoff.
* This design avoids webhook loss during crashes or restarts.

---

## 11. Webhook Design

### 11.1 Design Intent

The webhook system is designed to be **simple, reliable, and extensible**, while meeting the core requirement of notifying businesses about transaction events.

The **current implementation is intentionally optimized for Discord-style webhooks** (single URL, JSON payload, POST semantics). This matches a common real-world integration pattern and allows quick verification during development.

The design explicitly allows extension to other webhook consumers (custom servers, Slack-style endpoints, internal services) without changing the core domain model.

### 11.2 Events

The system emits webhooks for key domain events:

* `transaction.created`
* `account.created`

Event names are stable strings and versionable if needed in the future.

### 11.3 Payload Shape

Webhook payloads follow a generic envelope format:

* `event` (string)
* `id` (UUID, event identifier)
* `created_at` (timestamp, UTC)
* `data` (object, domain-specific payload)

Example (transaction event):

```json
{
  "event": "transaction.created",
  "id": "<uuid>",
  "created_at": "<timestamp>",
  "data": {
    "transaction_id": "<uuid>",
    "type": "credit",
    "amount": 1000,
    "account_id": "<uuid>"
  }
}
```

This envelope allows new event types and consumers to be added without breaking existing integrations.

### 11.4 Delivery Semantics

* Webhooks are delivered **asynchronously** after the main database transaction commits.
* Delivery is **best-effort**.
* Failures are logged and retried with exponential backoff.
* Webhook execution never blocks API responses.

### 11.5 Security

Webhook security is designed to be **configurable rather than prescriptive**.

* The system does not strictly enforce HTTPS-only webhook URLs.
* HTTPS is **recommended** for production deployments but HTTP is allowed for local development and testing.
* Timeouts and payload size limits are enforced to prevent resource exhaustion.
* Request signing (e.g., HMAC headers) is intentionally not implemented yet, but the webhook event model supports adding signatures without schema changes.

This is a deliberate trade-off to keep the system flexible while documenting recommended best practices.

---

## 12. Operational Considerations

### 12.1 Transactions and Concurrency

* All balance mutations occur inside database transactions.
* Row-level locking is used when mutating account balances.
* Transfers are implemented atomically: debit and credit succeed or fail together.

### 12.2 Idempotency

Idempotency is supported at the API boundary using an **Idempotency-Key** header:

* Keys are scoped per API key.
* Duplicate requests with the same idempotency key return the original response.
* This prevents double-spending on retries and network failures.

### 12.3 Rate Limiting

Rate limiting is applied per API key to prevent abuse and accidental overload.

* Implemented using an in-memory token-bucket style limiter.
* Each business ID has an associated bucket tracking request count and window reset.
* Limit and window are configurable at runtime.
* Requests exceeding the allowed rate return `429 TOO_MANY_REQUESTS`.
* Implemented at the middleware layer, ensuring centralized enforcement before handler execution.
* This design is simple and efficient for single-instance deployments; in multi-instance or distributed setups, a centralized store (Redis, etc.) is recommended for consistency.

### 12.4 Observability

The system includes basic structured logging.

**OpenTelemetry integration is intentionally deferred** to keep the core assignment focused on correctness and clarity. The architecture is compatible with adding:

* Distributed tracing
* Metrics export (Prometheus / OTLP)
* Correlated request IDs

This is a conscious trade-off documented here rather than an oversight.

---

## 13. Assumptions

* Single-currency system.
* Integer-based amounts (no floating point arithmetic).
* One balance per account.
* Business authentication is handled via API keys.
* Time is recorded in UTC.
* Webhook consumers are trusted to validate payloads.
* Local development uses Docker Compose with Postgres.

---

## 14. Trade-offs and Design Decisions

### 14.1 Simplicity vs. Accounting Correctness

The system favors a simplified balance model over full double-entry accounting. This reduces complexity but limits audit expressiveness.

### 14.2 Synchronous API, Asynchronous Webhooks

API calls return only after core state changes are committed. Side effects (webhooks) are deferred to avoid latency and cascading failures.

### 14.3 Offset-based Pagination

Offset pagination is simple to implement but may degrade on large datasets. Cursor-based pagination can be introduced later without breaking APIs.

### 14.4 Minimal Error Model

The API currently exposes only coarse HTTP error codes. Rich, structured error responses can be layered on later.

---

## 15. Summary

This document defines the assumptions, API design, data model, webhook architecture, operational behavior, and trade-offs of the Simple Transaction Service. It serves as the authoritative design specification for contributors and reviewers, and is intended to evolve alongside the implementation.
