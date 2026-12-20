use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::error::AppError;
use crate::routes::payloads::extract_namespace;
use crate::security::crypto::{constant_time_eq_str, generate_random_token, hmac_sha256_hex};
use crate::state::AppState;

#[derive(Deserialize)]
pub struct CreateWebhookReq {
    pub name: String,
    pub target_url: String,
    pub secret: Option<String>,
    #[serde(default = "default_events")]
    pub events: Vec<String>,
}

fn default_events() -> Vec<String> {
    vec![
        "order.created".to_string(),
        "payment.succeeded".to_string(),
        "queue.dlq".to_string(),
    ]
}

#[derive(Serialize)]
pub struct WebhookSubDto {
    pub id: Uuid,
    pub namespace: String,
    pub name: String,
    pub target_url: String,
    pub secret: String,
    pub events: Vec<String>,
    pub active: bool,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct TriggerWebhookReq {
    #[serde(default = "default_event_type")]
    pub event_type: String,
    #[serde(default = "default_payload")]
    pub payload: serde_json::Value,
    #[serde(default = "default_sim_status")]
    pub simulate_status_code: i32,
}

fn default_event_type() -> String {
    "order.created".to_string()
}
fn default_payload() -> serde_json::Value {
    serde_json::json!({ "orderId": 1001, "status": "confirmed" })
}
fn default_sim_status() -> i32 {
    200
}

pub async fn list_subscriptions(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<WebhookSubDto>>, AppError> {
    let ns = extract_namespace(&headers);
    let rows = sqlx::query(
        "SELECT id, namespace, name, target_url, secret, events, active, created_at FROM webhook_subscriptions WHERE namespace = $1 ORDER BY created_at DESC",
    )
    .bind(&ns)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(|r| WebhookSubDto {
                id: r.get("id"),
                namespace: r.get("namespace"),
                name: r.get("name"),
                target_url: r.get("target_url"),
                secret: r.get("secret"),
                events: r.get("events"),
                active: r.get("active"),
                created_at: r.get("created_at"),
            })
            .collect(),
    ))
}

pub async fn create_subscription(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateWebhookReq>,
) -> Result<(StatusCode, Json<WebhookSubDto>), AppError> {
    let ns = extract_namespace(&headers);
    let secret = req
        .secret
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| format!("whsec_{}", generate_random_token(18)));

    let row = sqlx::query(
        r#"
        INSERT INTO webhook_subscriptions (namespace, name, target_url, secret, events)
        VALUES ($1, $2, $3, $4, $5)
        RETURNING id, namespace, name, target_url, secret, events, active, created_at
        "#,
    )
    .bind(&ns)
    .bind(req.name.trim())
    .bind(req.target_url.trim())
    .bind(&secret)
    .bind(&req.events)
    .fetch_one(&state.db)
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(WebhookSubDto {
            id: row.get("id"),
            namespace: row.get("namespace"),
            name: row.get("name"),
            target_url: row.get("target_url"),
            secret: row.get("secret"),
            events: row.get("events"),
            active: row.get("active"),
            created_at: row.get("created_at"),
        }),
    ))
}

pub async fn delete_subscription(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let res = sqlx::query("DELETE FROM webhook_subscriptions WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Webhook subscription not found".to_string()));
    }
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

pub async fn trigger_delivery(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<TriggerWebhookReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let sub = sqlx::query(
        "SELECT namespace, target_url, secret FROM webhook_subscriptions WHERE id = $1",
    )
    .bind(id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Webhook subscription not found".to_string()))?;

    let ns: String = sub.get("namespace");
    let target_url: String = sub.get("target_url");
    let secret: String = sub.get("secret");

    let ts = Utc::now().timestamp().to_string();
    let payload_str = req.payload.to_string();
    let canonical = format!("{ts}.POST.{target_url}.{payload_str}");
    let sig = format!("sha256={}", hmac_sha256_hex(&secret, canonical.as_bytes()));

    let status_code = req.simulate_status_code.clamp(200, 599);
    let succeeded = (200..300).contains(&status_code);
    let attempts = if succeeded { 1 } else { 3 };
    let preview = if succeeded {
        "Simulated 2xx OK receipt (use /api/v1/webhooks/receiver to verify signature)"
    } else {
        "Simulated failure after 3 exponential backoff retries (1s, 2s, 4s)"
    };

    let del = sqlx::query(
        r#"
        INSERT INTO webhook_deliveries
            (subscription_id, namespace, event_type, payload, timestamp_header, signature_header, status_code, attempts, succeeded, response_preview)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        RETURNING id, created_at
        "#,
    )
    .bind(id)
    .bind(&ns)
    .bind(&req.event_type)
    .bind(&req.payload)
    .bind(&ts)
    .bind(&sig)
    .bind(status_code)
    .bind(attempts)
    .bind(succeeded)
    .bind(preview)
    .fetch_one(&state.db)
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "delivery_id": del.get::<Uuid, _>("id"),
            "target_url": target_url,
            "event_type": req.event_type,
            "headers": {
                "X-Timestamp": ts,
                "X-Signature-256": sig,
                "X-TestPod-Event": req.event_type
            },
            "status_code": status_code,
            "attempts": attempts,
            "succeeded": succeeded,
            "created_at": del.get::<DateTime<Utc>, _>("created_at")
        })),
    ))
}

pub async fn list_deliveries(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<serde_json::Value>>, AppError> {
    let ns = extract_namespace(&headers);
    let rows = sqlx::query(
        r#"
        SELECT id, subscription_id, event_type, payload, timestamp_header, signature_header, status_code, attempts, succeeded, response_preview, created_at
        FROM webhook_deliveries
        WHERE namespace = $1
        ORDER BY created_at DESC
        LIMIT 50
        "#,
    )
    .bind(&ns)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(
        rows.into_iter()
            .map(|r| {
                serde_json::json!({
                    "id": r.get::<Uuid, _>("id"),
                    "subscription_id": r.get::<Uuid, _>("subscription_id"),
                    "event_type": r.get::<String, _>("event_type"),
                    "payload": r.get::<serde_json::Value, _>("payload"),
                    "x_timestamp": r.get::<String, _>("timestamp_header"),
                    "x_signature_256": r.get::<String, _>("signature_header"),
                    "status_code": r.get::<i32, _>("status_code"),
                    "attempts": r.get::<i32, _>("attempts"),
                    "succeeded": r.get::<bool, _>("succeeded"),
                    "response_preview": r.get::<String, _>("response_preview"),
                    "created_at": r.get::<DateTime<Utc>, _>("created_at")
                })
            })
            .collect(),
    ))
}

pub async fn receiver_verify(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Json<serde_json::Value>, AppError> {
    let sig_header = headers
        .get("x-signature-256")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::unauthorized("Missing X-Signature-256 header"))?;
    let provided = sig_header.strip_prefix("sha256=").unwrap_or(sig_header);
    let ts = headers
        .get("x-timestamp")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let secret = headers
        .get("x-webhook-secret")
        .and_then(|v| v.to_str().ok())
        .unwrap_or(&state.config.hmac_default_secret);

    let body_sig = hmac_sha256_hex(secret, &body);
    let valid_body = constant_time_eq_str(provided, &body_sig);

    Ok(Json(serde_json::json!({
        "received": true,
        "valid_body_signature": valid_body,
        "timestamp": ts,
        "bytes": body.len(),
        "note": "Pass X-Webhook-Secret header to test custom subscription secrets"
    })))
}
