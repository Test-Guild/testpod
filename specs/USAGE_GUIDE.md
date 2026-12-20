# TestPod Specs & Tester Usage Guide

This folder contains machine-readable specs and ready-to-import examples for REST, GraphQL, and Message Queues.

| File | Purpose | How to Use |
|---|---|---|
| [openapi.yaml](file:///Users/bogireddy/Desktop/testpod/specs/openapi.yaml) | OpenAPI 3.1.0 spec covering REST, Auth, Payloads, Dynamic Endpoints, Queues & GraphQL | Import into Postman, Insomnia, Bruno, Hoppscotch, or Swagger Editor. Live JSON also at `GET https://localhost:8443/api/v1/openapi.json`. |
| [schema.graphql](file:///Users/bogireddy/Desktop/testpod/specs/schema.graphql) | GraphQL SDL schema | Import into Apollo Studio, Postman GraphQL, or Insomnia. Live SDL also at `GET https://localhost:8443/graphql/schema.sdl`. |
| [graphql-operations.graphql](file:///Users/bogireddy/Desktop/testpod/specs/graphql-operations.graphql) | Copy-pasteable Queries & Mutations | Open `https://localhost:8443/graphql` (GraphiQL) or use the UI at `/studio/graphql-queue`. |
| [queues-asyncapi.yaml](file:///Users/bogireddy/Desktop/testpod/specs/queues-asyncapi.yaml) | AsyncAPI 3.0 contract for Message Queues | Reference channel addresses, payload fields, `SKIP LOCKED` consume/ACK/NACK/DLQ states, and SSE events. |

## Quick Message Queue Test Flow (`curl`)

```bash
NS="queue-demo"
# 1. Create queue
curl -sk -X POST -H "X-Test-Namespace: $NS" -H "Content-Type: application/json" \
  -d '{"name":"orders-jobs","max_retries":2,"visibility_timeout_secs":15}' \
  https://localhost:8443/api/v1/queues

# 2. Publish message with priority & deduplication key
curl -sk -X POST -H "X-Test-Namespace: $NS" -H "Content-Type: application/json" \
  -d '{"payload":{"orderId":42},"priority":1,"dedup_key":"order-42"}' \
  https://localhost:8443/api/v1/queues/orders-jobs/publish

# 3. Consume (atomic SKIP LOCKED -> returns receipt_handle)
curl -sk -X POST -H "X-Test-Namespace: $NS" -H "Content-Type: application/json" \
  -d '{"batch_size":1}' \
  https://localhost:8443/api/v1/queues/orders-jobs/consume

# 4. ACK or NACK (or force DLQ)
curl -sk -X POST -H "X-Test-Namespace: $NS" -H "Content-Type: application/json" \
  -d '{"receipt_handle":"<RECEIPT_HANDLE>"}' \
  https://localhost:8443/api/v1/queues/orders-jobs/messages/<MSG_ID>/ack

# 5. Replay DLQ or watch live SSE depth
curl -sk -X POST -H "X-Test-Namespace: $NS" https://localhost:8443/api/v1/queues/orders-jobs/dlq/replay
curl -skN -H "X-Test-Namespace: $NS" https://localhost:8443/api/v1/queues/orders-jobs/stream
```

## Quick GraphQL Test Flow (`curl`)

```bash
curl -sk -X POST https://localhost:8443/graphql \
  -H "Content-Type: application/json" \
  -H "X-API-Key: tpk_demo_testpod_key_2026" \
  -d '{"query":"query { health { status postgres namespace } me { scheme username role } }"}'
```
