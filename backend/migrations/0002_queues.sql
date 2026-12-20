-- Durable Message Queue schema (Postgres SKIP LOCKED)

CREATE TABLE IF NOT EXISTS message_queues (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    namespace TEXT NOT NULL DEFAULT 'default',
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    max_retries INT NOT NULL DEFAULT 3,
    visibility_timeout_secs INT NOT NULL DEFAULT 30,
    dlq_enabled BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE(namespace, name)
);

CREATE TABLE IF NOT EXISTS queue_messages (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    queue_id UUID NOT NULL REFERENCES message_queues(id) ON DELETE CASCADE,
    namespace TEXT NOT NULL DEFAULT 'default',
    payload JSONB NOT NULL,
    headers JSONB NOT NULL DEFAULT '{}'::jsonb,
    priority INT NOT NULL DEFAULT 5,
    status TEXT NOT NULL DEFAULT 'ready', -- ready | inflight | acked | dead_letter
    attempts INT NOT NULL DEFAULT 0,
    max_retries INT NOT NULL DEFAULT 3,
    dedup_key TEXT,
    correlation_id TEXT,
    receipt_handle TEXT,
    last_error TEXT,
    available_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    visibility_expires_at TIMESTAMPTZ,
    acked_at TIMESTAMPTZ,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_queue_messages_dequeue
    ON queue_messages(queue_id, status, priority ASC, available_at ASC, created_at ASC);

CREATE UNIQUE INDEX IF NOT EXISTS idx_queue_messages_dedup
    ON queue_messages(queue_id, dedup_key)
    WHERE dedup_key IS NOT NULL;
