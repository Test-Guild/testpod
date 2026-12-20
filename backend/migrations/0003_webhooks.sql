-- Webhook Delivery Simulator & Outbox

CREATE TABLE IF NOT EXISTS webhook_subscriptions (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    namespace TEXT NOT NULL DEFAULT 'default',
    name TEXT NOT NULL,
    target_url TEXT NOT NULL,
    secret TEXT NOT NULL,
    events TEXT[] NOT NULL DEFAULT ARRAY['order.created', 'payment.succeeded', 'queue.dlq'],
    active BOOLEAN NOT NULL DEFAULT true,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS webhook_deliveries (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    subscription_id UUID NOT NULL REFERENCES webhook_subscriptions(id) ON DELETE CASCADE,
    namespace TEXT NOT NULL DEFAULT 'default',
    event_type TEXT NOT NULL,
    payload JSONB NOT NULL,
    timestamp_header TEXT NOT NULL,
    signature_header TEXT NOT NULL,
    status_code INT NOT NULL,
    attempts INT NOT NULL DEFAULT 1,
    succeeded BOOLEAN NOT NULL DEFAULT true,
    response_preview TEXT NOT NULL DEFAULT '',
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS idx_webhook_deliveries_ns_created
    ON webhook_deliveries(namespace, created_at DESC);
