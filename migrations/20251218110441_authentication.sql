CREATE TABLE businesses (
  id UUID PRIMARY KEY NOT NULL,
  name TEXT NOT NULL
);

CREATE TABLE api_keys (
  id UUID PRIMARY KEY NOT NULL,
  business_id UUID NOT NULL REFERENCES businesses(id),
  key_prefix TEXT NOT NULL,
  key_hash TEXT NOT NULL,
  revoked BOOLEAN DEFAULT false,
  created_at TIMESTAMPTZ DEFAULT now()
);

CREATE INDEX idx_api_keys_prefix ON api_keys(key_prefix);

CREATE TABLE accounts (
  id UUID PRIMARY KEY NOT NULL,
  business_id UUID NOT NULL REFERENCES businesses(id),
  name TEXT NOT NULL,
  balance BIGINT NOT NULL DEFAULT 0,
  created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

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
