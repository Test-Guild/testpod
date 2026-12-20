pub mod analytics;
pub mod chaos;
pub mod generator;
pub mod graphql;
pub mod health;
pub mod items;
pub mod methods;
pub mod payloads;
pub mod queues;
pub mod soap;
pub mod webhooks;

use axum::Json;
use axum::Router;
use axum::extract::{DefaultBodyLimit, Extension};
use axum::http::{HeaderValue, Method, header};
use axum::middleware;
use axum::routing::{any, delete, get, post, put};
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::decompression::RequestDecompressionLayer;
use tower_http::trace::TraceLayer;

use crate::auth::{handlers as auth_h, oauth};
use crate::security::{
    audit::audit_logging_middleware,
    headers::security_headers_middleware,
    rate_limit::rate_limit_middleware,
};
use crate::state::AppState;

pub fn build_router(state: AppState) -> Router {
    let allowed_origins: Vec<HeaderValue> = state
        .config
        .cors_allow_origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();

    let cors = if allowed_origins.is_empty() {
        CorsLayer::permissive()
    } else {
        CorsLayer::new()
            .allow_origin(AllowOrigin::list(allowed_origins))
            .allow_methods([
                Method::GET,
                Method::POST,
                Method::PUT,
                Method::PATCH,
                Method::DELETE,
                Method::OPTIONS,
                Method::HEAD,
                Method::TRACE,
            ])
            .allow_headers([
                header::AUTHORIZATION,
                header::CONTENT_TYPE,
                header::ACCEPT,
                header::IF_MATCH,
                header::HeaderName::from_static("x-api-key"),
                header::HeaderName::from_static("x-signature-256"),
                header::HeaderName::from_static("x-timestamp"),
                header::HeaderName::from_static("x-test-namespace"),
                header::HeaderName::from_static("x-test-run-id"),
                header::HeaderName::from_static("x-load-test-bypass"),
                header::HeaderName::from_static("idempotency-key"),
                header::HeaderName::from_static("x-csrf-token"),
            ])
            .allow_credentials(true)
    };

    Router::new()
        // Health & Observability
        .route("/healthz", get(health::healthz))
        .route("/readyz", get(health::readyz))
        .route("/metrics", get(health::prometheus_metrics))
        .route("/api/v1/openapi.json", get(openapi_spec))
        // OIDC / OAuth2 Discovery & Endpoints
        .route("/.well-known/openid-configuration", get(oauth::openid_configuration))
        .route("/.well-known/jwks.json", get(oauth::jwks_endpoint))
        .route("/oauth/authorize", get(oauth::authorize_info).post(oauth::authorize_approve))
        .route("/oauth/token", post(oauth::token_endpoint))
        .route("/oauth/introspect", post(oauth::introspect))
        .route("/oauth/revoke", post(oauth::revoke))
        .route("/oauth/userinfo", get(oauth::userinfo))
        // Authentication & Security Lab
        .route("/api/v1/auth/register", post(auth_h::register))
        .route("/api/v1/auth/login", post(auth_h::login))
        .route("/api/v1/auth/refresh", post(auth_h::refresh_token))
        .route("/api/v1/auth/logout", post(auth_h::logout))
        .route("/api/v1/auth/me", get(auth_h::me))
        .route("/api/v1/auth/basic-challenge", get(auth_h::basic_challenge))
        .route("/api/v1/auth/digest-challenge", get(auth_h::digest_challenge))
        .route("/api/v1/auth/api-keys", get(auth_h::list_api_keys).post(auth_h::create_api_key))
        .route("/api/v1/auth/api-keys/{id}", delete(auth_h::revoke_api_key))
        .route("/api/v1/auth/session/login", post(auth_h::session_login))
        .route("/api/v1/auth/session/me", get(auth_h::session_me))
        .route("/api/v1/auth/session/logout", post(auth_h::session_logout))
        .route("/api/v1/auth/hmac-sign", post(auth_h::hmac_sign_helper))
        .route("/api/v1/auth/hmac-verify", post(auth_h::hmac_verify_endpoint))
        .route("/api/v1/auth/mtls-inspect", get(auth_h::mtls_inspect))
        .route("/api/v1/auth/oauth-clients", get(oauth::list_oauth_clients).post(oauth::create_oauth_client))
        .route("/api/v1/auth/protected/{scheme}", any(auth_h::protected_probe))
        // HTTP Methods Matrix (GET, POST, PUT, PATCH, DELETE, OPTIONS, TRACE, HEAD, etc.)
        .route("/api/v1/methods", any(methods::method_echo))
        .route("/api/v1/methods/{*rest}", any(methods::method_echo))
        // Payload Input/Output Negotiation, XML, Multipart, Binary, Files
        .route("/api/v1/payloads/echo", any(payloads::payload_echo))
        .route("/api/v1/payloads/xml", post(payloads::xml_echo))
        .route("/api/v1/payloads/multipart", post(payloads::multipart_upload))
        .route("/api/v1/payloads/binary", post(payloads::binary_upload))
        .route("/api/v1/payloads/binary/{kb}", get(payloads::binary_download))
        .route("/api/v1/payloads/sample/{fmt}", get(payloads::sample_download))
        .route("/api/v1/files", get(payloads::list_files))
        .route("/api/v1/files/{id}/download", get(payloads::download_file))
        .route("/api/v1/files/{id}", delete(payloads::delete_file))
        // Dynamic REST Endpoint Generator + Runtime Mock Dispatcher
        .route(
            "/api/v1/generator/endpoints",
            get(generator::list_endpoints).post(generator::create_endpoint),
        )
        .route(
            "/api/v1/generator/endpoints/{id}",
            put(generator::update_endpoint).delete(generator::delete_endpoint),
        )
        .route(
            "/api/v1/generator/endpoints/{id}/records",
            get(generator::list_endpoint_records),
        )
        .route("/mock/{namespace}/{*slug}", any(generator::dispatch_mock))
        // Built-in Stateful CRUD Items (Postgres-backed)
        .route("/api/v1/items", get(items::list_items).post(items::create_item))
        .route("/api/v1/items/seed", post(items::seed_items))
        .route("/api/v1/items/bulk-delete", post(items::bulk_delete_items))
        .route(
            "/api/v1/items/{id}",
            get(items::get_item)
                .put(items::update_item)
                .patch(items::patch_item)
                .delete(items::delete_item),
        )
        // Chaos, Latency, Status Codes, Streaming, WebSockets
        .route("/api/v1/status/{code}", any(chaos::status_code))
        .route("/api/v1/chaos/delay/{ms}", any(chaos::delay))
        .route("/api/v1/chaos/flaky", any(chaos::flaky))
        .route("/api/v1/chaos/large/{kb}", get(chaos::large_payload))
        .route("/api/v1/stream/sse", get(chaos::sse_stream))
        .route("/api/v1/ws", get(chaos::ws_handler))
        // Durable Message Queues (Postgres SKIP LOCKED)
        .route("/api/v1/queues", get(queues::list_queues).post(queues::create_queue))
        .route("/api/v1/queues/{name}", delete(queues::delete_queue))
        .route("/api/v1/queues/{name}/publish", post(queues::publish_messages))
        .route("/api/v1/queues/{name}/consume", post(queues::consume_messages))
        .route("/api/v1/queues/{name}/messages", get(queues::list_messages))
        .route("/api/v1/queues/{name}/messages/{id}/ack", post(queues::ack_message))
        .route("/api/v1/queues/{name}/messages/{id}/nack", post(queues::nack_message))
        .route("/api/v1/queues/{name}/dlq/replay", post(queues::replay_dlq))
        .route("/api/v1/queues/{name}/purge", post(queues::purge_queue))
        .route("/api/v1/queues/{name}/stream", get(queues::queue_sse_stream))
        // GraphQL & GraphiQL Playground
        .route("/graphql", get(graphql::graphiql).post(graphql::graphql_handler))
        .route("/graphql/schema.sdl", get(graphql::schema_sdl))
        // SOAP 1.1/1.2 + WSDL
        .route("/soap", get(soap::get_wsdl).post(soap::handle_soap))
        // Webhook Delivery Simulator & Outbox
        .route(
            "/api/v1/webhooks",
            get(webhooks::list_subscriptions).post(webhooks::create_subscription),
        )
        .route("/api/v1/webhooks/{id}", delete(webhooks::delete_subscription))
        .route("/api/v1/webhooks/{id}/trigger", post(webhooks::trigger_delivery))
        .route("/api/v1/webhooks/deliveries", get(webhooks::list_deliveries))
        .route("/api/v1/webhooks/receiver", post(webhooks::receiver_verify))
        // Analytics & Namespace Isolation Cleanup
        .route(
            "/api/v1/analytics/logs",
            get(analytics::list_logs).delete(analytics::clear_logs),
        )
        .route("/api/v1/analytics/summary", get(analytics::summary))
        .route("/api/v1/namespaces/{namespace}", delete(analytics::purge_namespace))
        // Middleware stack
        .layer(DefaultBodyLimit::max(50 * 1024 * 1024))
        .layer(RequestDecompressionLayer::new())
        .layer(CompressionLayer::new())
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(middleware::from_fn(security_headers_middleware))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            rate_limit_middleware,
        ))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            audit_logging_middleware,
        ))
        .layer(Extension(graphql::build_schema(state.clone())))
        .with_state(state)
}

async fn openapi_spec() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "openapi": "3.1.0",
        "info": {
            "title": "TestPod API, GraphQL & Message Queue Sandbox",
            "version": "1.1.0",
            "description": "Self-contained Rust Axum + PostgreSQL testing sandbox supporting all HTTP methods, auth schemes, payload formats, dynamic endpoint generation, GraphQL (with GraphiQL), durable message queues (SKIP LOCKED + DLQ), and chaos/load testing."
        },
        "servers": [
            { "url": "https://localhost:8443", "description": "Nginx TLS 1.3 Gateway" },
            { "url": "https://localhost:9443", "description": "Direct Rust Rustls API (supports HTTP TRACE)" }
        ],
        "components": {
            "securitySchemes": {
                "basicAuth": { "type": "http", "scheme": "basic" },
                "bearerAuth": { "type": "http", "scheme": "bearer", "bearerFormat": "JWT" },
                "apiKeyAuth": { "type": "apiKey", "in": "header", "name": "X-API-Key" },
                "cookieAuth": { "type": "apiKey", "in": "cookie", "name": "testpod_session" },
                "hmacSignature": { "type": "apiKey", "in": "header", "name": "X-Signature-256" }
            },
            "parameters": {
                "NamespaceHeader": {
                    "name": "X-Test-Namespace",
                    "in": "header",
                    "required": false,
                    "schema": { "type": "string", "default": "default" },
                    "description": "Isolates items, queues, dynamic endpoints, files, and audit logs per test run."
                }
            }
        },
        "paths": {
            "/healthz": { "get": { "tags": ["System"], "summary": "Liveness probe" } },
            "/readyz": { "get": { "tags": ["System"], "summary": "Readiness probe (checks PostgreSQL)" } },
            "/metrics": { "get": { "tags": ["System"], "summary": "Prometheus metrics exposition" } },
            "/api/v1/methods": { "get": { "tags": ["Methods"], "summary": "Echo GET, POST, PUT, PATCH, DELETE, OPTIONS, HEAD, TRACE" } },
            "/api/v1/auth/login": { "post": { "tags": ["Auth"], "summary": "Issue JWT access & refresh token pair" } },
            "/api/v1/auth/basic-challenge": { "get": { "tags": ["Auth"], "summary": "HTTP Basic Auth 401 challenge", "security": [{ "basicAuth": [] }] } },
            "/api/v1/auth/digest-challenge": { "get": { "tags": ["Auth"], "summary": "HTTP Digest Auth RFC 7616 challenge" } },
            "/api/v1/auth/api-keys": { "get": { "tags": ["Auth"], "summary": "List API keys" }, "post": { "tags": ["Auth"], "summary": "Create API key" } },
            "/api/v1/auth/protected/{scheme}": { "get": { "tags": ["Auth"], "summary": "Verify any auth scheme (none, basic, api_key, bearer, oauth2, digest, hmac, cookie, mtls, any)" } },
            "/oauth/authorize": { "get": { "tags": ["OAuth2"], "summary": "Inspect OAuth2 authorization request" }, "post": { "tags": ["OAuth2"], "summary": "Approve consent & issue auth code (supports PKCE S256)" } },
            "/oauth/token": { "post": { "tags": ["OAuth2"], "summary": "Token endpoint (authorization_code, client_credentials, refresh_token)" } },
            "/api/v1/payloads/echo": { "post": { "tags": ["Payloads"], "summary": "Content negotiation & echo (JSON, XML, Text, CSV, Form, NDJSON, Binary)" } },
            "/api/v1/payloads/multipart": { "post": { "tags": ["Payloads"], "summary": "Multipart file + field upload stored in PostgreSQL" } },
            "/api/v1/payloads/binary": { "post": { "tags": ["Payloads"], "summary": "Raw binary octet-stream upload" } },
            "/api/v1/generator/endpoints": { "get": { "tags": ["Dynamic Generator"], "summary": "List generated REST endpoints" }, "post": { "tags": ["Dynamic Generator"], "summary": "Create/upsert custom REST endpoint under /mock/{namespace}/{slug}" } },
            "/api/v1/items": { "get": { "tags": ["CRUD Items"], "summary": "Paginated/sorted/filtered Postgres items" }, "post": { "tags": ["CRUD Items"], "summary": "Create item (supports Idempotency-Key)" } },
            "/api/v1/items/{id}": { "get": { "tags": ["CRUD Items"], "summary": "Get item with ETag" }, "put": { "tags": ["CRUD Items"], "summary": "Replace item (supports If-Match)" }, "patch": { "tags": ["CRUD Items"], "summary": "Partial update (supports If-Match)" }, "delete": { "tags": ["CRUD Items"], "summary": "Delete item" } },
            "/api/v1/queues": { "get": { "tags": ["Message Queues"], "summary": "List queues with ready/inflight/acked/dlq counts" }, "post": { "tags": ["Message Queues"], "summary": "Create durable queue" } },
            "/api/v1/queues/{name}": { "delete": { "tags": ["Message Queues"], "summary": "Delete queue and all messages" } },
            "/api/v1/queues/{name}/publish": { "post": { "tags": ["Message Queues"], "summary": "Publish single or batch messages (priority, delay_secs, dedup_key)" } },
            "/api/v1/queues/{name}/consume": { "post": { "tags": ["Message Queues"], "summary": "Atomic dequeue via Postgres FOR UPDATE SKIP LOCKED" } },
            "/api/v1/queues/{name}/messages": { "get": { "tags": ["Message Queues"], "summary": "Inspect queue messages filtered by status" } },
            "/api/v1/queues/{name}/messages/{id}/ack": { "post": { "tags": ["Message Queues"], "summary": "Acknowledge message completion" } },
            "/api/v1/queues/{name}/messages/{id}/nack": { "post": { "tags": ["Message Queues"], "summary": "Negative-ack (retry or route to DLQ)" } },
            "/api/v1/queues/{name}/dlq/replay": { "post": { "tags": ["Message Queues"], "summary": "Replay dead-letter messages back to ready" } },
            "/api/v1/queues/{name}/purge": { "post": { "tags": ["Message Queues"], "summary": "Purge all messages in queue" } },
            "/api/v1/queues/{name}/stream": { "get": { "tags": ["Message Queues"], "summary": "SSE live queue depth stream" } },
            "/graphql": { "get": { "tags": ["GraphQL"], "summary": "GraphiQL Interactive IDE" }, "post": { "tags": ["GraphQL"], "summary": "Execute GraphQL queries & mutations (depth<=10, complexity<=100)" } },
            "/graphql/schema.sdl": { "get": { "tags": ["GraphQL"], "summary": "Download GraphQL SDL schema" } },
            "/api/v1/status/{code}": { "get": { "tags": ["Chaos & Load"], "summary": "Return arbitrary HTTP status code" } },
            "/api/v1/chaos/delay/{ms}": { "get": { "tags": ["Chaos & Load"], "summary": "Delayed response (0..30000ms)" } },
            "/api/v1/chaos/flaky": { "get": { "tags": ["Chaos & Load"], "summary": "Probabilistic failure generator" } },
            "/api/v1/chaos/large/{kb}": { "get": { "tags": ["Chaos & Load"], "summary": "Deterministic large payload (1..10240KB)" } },
            "/api/v1/stream/sse": { "get": { "tags": ["Chaos & Load"], "summary": "Server-Sent Events heartbeat stream" } },
            "/api/v1/ws": { "get": { "tags": ["Chaos & Load"], "summary": "WebSocket echo & broadcast" } },
            "/api/v1/namespaces/{namespace}": { "delete": { "tags": ["Isolation"], "summary": "Purge all items, queues, endpoints, files, and logs in namespace" } }
        }
    }))
}
