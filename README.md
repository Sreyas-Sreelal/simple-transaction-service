# Simple Transaction Service

A minimal, production-oriented transaction service built in **Rust (Axum + SQLx)**. The service supports businesses, accounts, atomic transactions (credit, debit, transfer), idempotent APIs, and reliable webhook delivery.

This repository is structured as a system-design exercise with an emphasis on correctness, clarity, and operational trade-offs.

---

## Features

* API-key–based authentication
* Business and account management
* Atomic financial transactions (credit, debit, transfer)
* Idempotency for transaction APIs
* Reliable webhook delivery via background worker
* PostgreSQL-backed persistence
* OpenAPI documentation (Swagger UI)
* One-command local setup using Docker Compose
* Per-business API rate limiting via middleware


---

## Tech Stack

* **Language**: Rust
* **Web framework**: Axum
* **Database**: PostgreSQL
* **ORM / DB access**: SQLx
* **API docs**: Utoipa (OpenAPI 3.1)
* **Async runtime**: Tokio

---

## Project Structure

```
├── src/
│   ├── app.rs              # Router + OpenAPI wiring
│   ├── main.rs             # Application entry point
│   ├── routes/             # HTTP handlers
│   ├── services/           # Domain logic
│   ├── models/             # Data models / DTOs
│   ├── middleware/         # API key, rate limiting
│   ├── webhook_worker.rs   # Async webhook dispatcher
│   └── db.rs               # Database connection
├── migrations/             # SQLx migrations
├── docker-compose.yml
├── DESIGN.md               # Design specification
└── README.md
```

---

## Local Development

### Prerequisites

* Docker + Docker Compose
* Rust (only required if running outside Docker)

---

## Running with Docker Compose

Start the API and database:

```bash
docker compose up
```

This will start:

* API server on `http://localhost:8000`
* PostgreSQL on `localhost:5432`

Database migrations are automatically applied at startup.

---

## Environment Variables

The following environment variables are used:

```
DATABASE_URL=postgres://postgres:postgres@db:5432/transactions
```

Defaults are provided via `docker-compose.yml` for local development.

---

## API Documentation

### Swagger UI

Interactive API documentation is available at:

```
http://localhost:8000/swagger-ui
```

### OpenAPI JSON

```
http://localhost:8000/api-docs/openapi.json
```

The OpenAPI spec is generated directly from the code using `utoipa`, ensuring it stays in sync with handlers and models.

---

## Authentication

All protected endpoints require an API key.

The API key must be passed using the `Authorization` header:

```
Authorization: Bearer <api_key>
```

The key prefix is used for lookup; the secret is validated using a secure hash comparison.

---

## Example Requests

### Create Business (Public)

```bash
curl -X POST http://localhost:8000/create_business \
  -H "Content-Type: application/json" \
  -d '{"name": "Acme Corp"}'
```

Response:

```json
{
  "business_id": "<uuid>",
  "api_key": "<secret>"
}
```

---

### Create Account

```bash
curl -X POST http://localhost:8000/business/account \
  -H "Authorization: Bearer <api_key>" \
  -H "Content-Type: application/json" \
  -d '{"name": "Main Account"}'
```

---

### Credit Account

```bash
curl -X POST http://localhost:8000/transactions/credit \
  -H "Authorization: Bearer <api_key>" \
  -H "Idempotency-Key: credit-123" \
  -H "Content-Type: application/json" \
  -d '{
    "account_id": "<uuid>",
    "amount": 1000,
    "reference": "initial-funding"
  }'
```

---

### Transfer Funds

```bash
curl -X POST http://localhost:8000/transactions/transfer \
  -H "Authorization: Bearer <api_key>" \
  -H "Idempotency-Key: transfer-456" \
  -H "Content-Type: application/json" \
  -d '{
    "from_account_id": "<uuid>",
    "to_account_id": "<uuid>",
    "amount": 250
  }'
```

---

### Register Webhook

```bash
curl -X POST http://localhost:8000/webhooks \
  -H "Authorization: Bearer <api_key>" \
  -H "Content-Type: application/json" \
  -d '{"url": "http://localhost:9000/webhook"}'
```

---

## Webhooks

* Webhooks are delivered asynchronously by a background worker.
* Events are persisted before delivery to guarantee retries.
* The current payload format is compatible with Discord-style webhooks.
---

## Design Notes

For detailed design decisions, assumptions, trade-offs, and schema documentation, see:

* **DESIGN.md**

---

## Future Improvements

* OpenTelemetry integration (traces, metrics)
* Webhook request signing (HMAC)
* Distributed rate limiting for multi-instance deployments

---
