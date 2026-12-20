use std::convert::Infallible;
use std::time::Duration;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::sse::{Event, KeepAlive, Sse};
use chrono::{DateTime, Utc};
use futures::stream::Stream;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::error::AppError;
use crate::routes::payloads::extract_namespace;
use crate::security::crypto::generate_random_token;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct CreateQueueReq {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_max_retries")]
    pub max_retries: i32,
    #[serde(default = "default_vis_timeout")]
    pub visibility_timeout_secs: i32,
    #[serde(default = "default_true")]
    pub dlq_enabled: bool,
}

fn default_max_retries() -> i32 {
    3
}
fn default_vis_timeout() -> i32 {
    30
}
fn default_true() -> bool {
    true
}

#[derive(Serialize)]
pub struct QueueSummaryDto {
    pub id: Uuid,
    pub namespace: String,
    pub name: String,
    pub description: String,
    pub max_retries: i32,
    pub visibility_timeout_secs: i32,
    pub dlq_enabled: bool,
    pub ready_count: i64,
    pub inflight_count: i64,
    pub acked_count: i64,
    pub dlq_count: i64,
    pub created_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct PublishMessageItem {
    pub payload: serde_json::Value,
    #[serde(default = "default_json_obj")]
    pub headers: serde_json::Value,
    #[serde(default = "default_priority")]
    pub priority: i32,
    #[serde(default)]
    pub delay_secs: i64,
    pub dedup_key: Option<String>,
    pub correlation_id: Option<String>,
}

fn default_json_obj() -> serde_json::Value {
    serde_json::json!({})
}
fn default_priority() -> i32 {
    5
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum PublishReq {
    Batch { messages: Vec<PublishMessageItem> },
    Single(PublishMessageItem),
}

#[derive(Deserialize)]
pub struct ConsumeReq {
    #[serde(default = "default_one")]
    pub batch_size: i64,
    pub visibility_timeout_secs: Option<i32>,
}

fn default_one() -> i64 {
    1
}

#[derive(Deserialize)]
pub struct AckReq {
    pub receipt_handle: Option<String>,
}

#[derive(Deserialize)]
pub struct NackReq {
    pub receipt_handle: Option<String>,
    pub error: Option<String>,
    #[serde(default)]
    pub delay_secs: i64,
    #[serde(default)]
    pub force_dlq: bool,
}

#[derive(Deserialize)]
pub struct ListMessagesQuery {
    pub status: Option<String>,
    #[serde(default = "default_msg_limit")]
    pub limit: i64,
}

fn default_msg_limit() -> i64 {
    50
}

#[derive(Serialize, Clone)]
pub struct QueueMessageDto {
    pub id: Uuid,
    pub queue_id: Uuid,
    pub namespace: String,
    pub payload: serde_json::Value,
    pub headers: serde_json::Value,
    pub priority: i32,
    pub status: String,
    pub attempts: i32,
    pub max_retries: i32,
    pub dedup_key: Option<String>,
    pub correlation_id: Option<String>,
    pub receipt_handle: Option<String>,
    pub last_error: Option<String>,
    pub available_at: DateTime<Utc>,
    pub visibility_expires_at: Option<DateTime<Utc>>,
    pub acked_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

fn map_msg(r: sqlx::postgres::PgRow) -> QueueMessageDto {
    QueueMessageDto {
        id: r.get("id"),
        queue_id: r.get("queue_id"),
        namespace: r.get("namespace"),
        payload: r.get("payload"),
        headers: r.get("headers"),
        priority: r.get("priority"),
        status: r.get("status"),
        attempts: r.get("attempts"),
        max_retries: r.get("max_retries"),
        dedup_key: r.get("dedup_key"),
        correlation_id: r.get("correlation_id"),
        receipt_handle: r.get("receipt_handle"),
        last_error: r.get("last_error"),
        available_at: r.get("available_at"),
        visibility_expires_at: r.get("visibility_expires_at"),
        acked_at: r.get("acked_at"),
        created_at: r.get("created_at"),
    }
}

pub async fn fetch_queues_for_ns(db: &PgPool, ns: &str) -> Result<Vec<QueueSummaryDto>, AppError> {
    let rows = sqlx::query(
        r#"
        SELECT
            q.id, q.namespace, q.name, q.description, q.max_retries, q.visibility_timeout_secs, q.dlq_enabled, q.created_at,
            COUNT(m.id) FILTER (WHERE m.status = 'ready')::bigint AS ready_count,
            COUNT(m.id) FILTER (WHERE m.status = 'inflight')::bigint AS inflight_count,
            COUNT(m.id) FILTER (WHERE m.status = 'acked')::bigint AS acked_count,
            COUNT(m.id) FILTER (WHERE m.status = 'dead_letter')::bigint AS dlq_count
        FROM message_queues q
        LEFT JOIN queue_messages m ON m.queue_id = q.id
        WHERE q.namespace = $1
        GROUP BY q.id
        ORDER BY q.created_at DESC
        "#,
    )
    .bind(ns)
    .fetch_all(db)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| QueueSummaryDto {
            id: r.get("id"),
            namespace: r.get("namespace"),
            name: r.get("name"),
            description: r.get("description"),
            max_retries: r.get("max_retries"),
            visibility_timeout_secs: r.get("visibility_timeout_secs"),
            dlq_enabled: r.get("dlq_enabled"),
            ready_count: r.get("ready_count"),
            inflight_count: r.get("inflight_count"),
            acked_count: r.get("acked_count"),
            dlq_count: r.get("dlq_count"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn list_queues(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<QueueSummaryDto>>, AppError> {
    let ns = extract_namespace(&headers);
    let queues = fetch_queues_for_ns(&state.db, &ns).await?;
    Ok(Json(queues))
}

pub async fn create_queue_db(
    db: &PgPool,
    ns: &str,
    req: CreateQueueReq,
) -> Result<QueueSummaryDto, AppError> {
    let clean_name = req.name.trim().to_lowercase();
    if clean_name.is_empty() {
        return Err(AppError::BadRequest("Queue name cannot be empty".to_string()));
    }
    let row = sqlx::query(
        r#"
        INSERT INTO message_queues (namespace, name, description, max_retries, visibility_timeout_secs, dlq_enabled)
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (namespace, name) DO UPDATE SET
            description = EXCLUDED.description,
            max_retries = EXCLUDED.max_retries,
            visibility_timeout_secs = EXCLUDED.visibility_timeout_secs,
            dlq_enabled = EXCLUDED.dlq_enabled
        RETURNING id, namespace, name, description, max_retries, visibility_timeout_secs, dlq_enabled, created_at
        "#,
    )
    .bind(ns)
    .bind(&clean_name)
    .bind(&req.description)
    .bind(req.max_retries.clamp(1, 20))
    .bind(req.visibility_timeout_secs.clamp(5, 3600))
    .bind(req.dlq_enabled)
    .fetch_one(db)
    .await?;

    Ok(QueueSummaryDto {
        id: row.get("id"),
        namespace: row.get("namespace"),
        name: row.get("name"),
        description: row.get("description"),
        max_retries: row.get("max_retries"),
        visibility_timeout_secs: row.get("visibility_timeout_secs"),
        dlq_enabled: row.get("dlq_enabled"),
        ready_count: 0,
        inflight_count: 0,
        acked_count: 0,
        dlq_count: 0,
        created_at: row.get("created_at"),
    })
}

pub async fn create_queue(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateQueueReq>,
) -> Result<(StatusCode, Json<QueueSummaryDto>), AppError> {
    let ns = extract_namespace(&headers);
    let q = create_queue_db(&state.db, &ns, req).await?;
    Ok((StatusCode::CREATED, Json(q)))
}

pub async fn delete_queue(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let ns = extract_namespace(&headers);
    let res = sqlx::query("DELETE FROM message_queues WHERE namespace = $1 AND name = $2")
        .bind(&ns)
        .bind(name.trim().to_lowercase())
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Queue not found".to_string()));
    }
    Ok(Json(serde_json::json!({ "deleted": true, "queue": name, "namespace": ns })))
}

pub async fn publish_messages_db(
    db: &PgPool,
    ns: &str,
    queue_name: &str,
    items: Vec<PublishMessageItem>,
) -> Result<Vec<QueueMessageDto>, AppError> {
    let q_row = sqlx::query(
        "SELECT id, max_retries FROM message_queues WHERE namespace = $1 AND name = $2",
    )
    .bind(ns)
    .bind(queue_name.trim().to_lowercase())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("Queue '{queue_name}' not found in namespace '{ns}'")))?;

    let queue_id: Uuid = q_row.get("id");
    let max_retries: i32 = q_row.get("max_retries");
    let mut published = Vec::new();

    for item in items {
        let available_at = Utc::now() + chrono::Duration::seconds(item.delay_secs.clamp(0, 86_400));
        let clean_dedup = item.dedup_key.as_deref().map(str::trim).filter(|s| !s.is_empty());

        let row_opt = sqlx::query(
            r#"
            INSERT INTO queue_messages
                (queue_id, namespace, payload, headers, priority, max_retries, dedup_key, correlation_id, available_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            ON CONFLICT DO NOTHING
            RETURNING *
            "#,
        )
        .bind(queue_id)
        .bind(ns)
        .bind(&item.payload)
        .bind(&item.headers)
        .bind(item.priority.clamp(1, 10))
        .bind(max_retries)
        .bind(clean_dedup)
        .bind(item.correlation_id.as_deref())
        .bind(available_at)
        .fetch_optional(db)
        .await?;

        if let Some(row) = row_opt {
            published.push(map_msg(row));
        }
    }

    Ok(published)
}

pub async fn publish_messages(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
    Json(req): Json<PublishReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let ns = extract_namespace(&headers);
    let items = match req {
        PublishReq::Single(m) => vec![m],
        PublishReq::Batch { messages } => messages,
    };
    if items.is_empty() {
        return Err(AppError::BadRequest("No messages provided".to_string()));
    }
    let published = publish_messages_db(&state.db, &ns, &name, items).await?;
    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "queue": name,
            "namespace": ns,
            "published_count": published.len(),
            "messages": published
        })),
    ))
}

pub async fn consume_messages_db(
    db: &PgPool,
    ns: &str,
    queue_name: &str,
    batch_size: i64,
    vis_override: Option<i32>,
) -> Result<Vec<QueueMessageDto>, AppError> {
    let q_row = sqlx::query(
        "SELECT id, visibility_timeout_secs FROM message_queues WHERE namespace = $1 AND name = $2",
    )
    .bind(ns)
    .bind(queue_name.trim().to_lowercase())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::NotFound(format!("Queue '{queue_name}' not found")))?;

    let queue_id: Uuid = q_row.get("id");
    let default_vis: i32 = q_row.get("visibility_timeout_secs");
    let vis_secs = vis_override.unwrap_or(default_vis).clamp(5, 3600);
    let limit = batch_size.clamp(1, 20);
    let expires_at = Utc::now() + chrono::Duration::seconds(vis_secs as i64);

    let mut tx = db.begin().await?;
    let candidate_ids: Vec<(Uuid,)> = sqlx::query_as(
        r#"
        SELECT id FROM queue_messages
        WHERE queue_id = $1 AND status = 'ready' AND available_at <= now()
        ORDER BY priority ASC, available_at ASC, created_at ASC
        LIMIT $2
        FOR UPDATE SKIP LOCKED
        "#,
    )
    .bind(queue_id)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await?;

    let mut consumed = Vec::new();
    for (msg_id,) in candidate_ids {
        let receipt = format!("rcpt_{}", generate_random_token(16));
        let row = sqlx::query(
            r#"
            UPDATE queue_messages SET
                status = 'inflight',
                attempts = attempts + 1,
                receipt_handle = $2,
                visibility_expires_at = $3,
                updated_at = now()
            WHERE id = $1
            RETURNING *
            "#,
        )
        .bind(msg_id)
        .bind(&receipt)
        .bind(expires_at)
        .fetch_one(&mut *tx)
        .await?;
        consumed.push(map_msg(row));
    }

    tx.commit().await?;
    Ok(consumed)
}

pub async fn consume_messages(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
    body: Option<Json<ConsumeReq>>,
) -> Result<Json<serde_json::Value>, AppError> {
    let ns = extract_namespace(&headers);
    let req = body.map(|b| b.0).unwrap_or(ConsumeReq {
        batch_size: 1,
        visibility_timeout_secs: None,
    });
    let messages =
        consume_messages_db(&state.db, &ns, &name, req.batch_size, req.visibility_timeout_secs)
            .await?;
    Ok(Json(serde_json::json!({
        "queue": name,
        "namespace": ns,
        "count": messages.len(),
        "messages": messages
    })))
}

pub async fn ack_message_db(
    db: &PgPool,
    ns: &str,
    queue_name: &str,
    msg_id: Uuid,
    receipt_handle: Option<&str>,
) -> Result<QueueMessageDto, AppError> {
    let row = sqlx::query(
        r#"
        UPDATE queue_messages m SET
            status = 'acked',
            acked_at = now(),
            visibility_expires_at = NULL,
            updated_at = now()
        FROM message_queues q
        WHERE m.queue_id = q.id
          AND q.namespace = $1
          AND q.name = $2
          AND m.id = $3
          AND ($4::text IS NULL OR m.receipt_handle = $4)
        RETURNING m.*
        "#,
    )
    .bind(ns)
    .bind(queue_name.trim().to_lowercase())
    .bind(msg_id)
    .bind(receipt_handle)
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::NotFound("Message not found or receipt handle mismatch".to_string()))?;

    Ok(map_msg(row))
}

pub async fn ack_message(
    State(state): State<AppState>,
    Path((name, id)): Path<(String, Uuid)>,
    headers: HeaderMap,
    body: Option<Json<AckReq>>,
) -> Result<Json<QueueMessageDto>, AppError> {
    let ns = extract_namespace(&headers);
    let receipt = body.and_then(|b| b.0.receipt_handle);
    let msg = ack_message_db(&state.db, &ns, &name, id, receipt.as_deref()).await?;
    Ok(Json(msg))
}

pub async fn nack_message_db(
    db: &PgPool,
    ns: &str,
    queue_name: &str,
    msg_id: Uuid,
    req: NackReq,
) -> Result<QueueMessageDto, AppError> {
    let existing = sqlx::query(
        r#"
        SELECT m.attempts, m.max_retries, q.dlq_enabled
        FROM queue_messages m
        JOIN message_queues q ON q.id = m.queue_id
        WHERE q.namespace = $1 AND q.name = $2 AND m.id = $3
          AND ($4::text IS NULL OR m.receipt_handle = $4)
        "#,
    )
    .bind(ns)
    .bind(queue_name.trim().to_lowercase())
    .bind(msg_id)
    .bind(req.receipt_handle.as_deref())
    .fetch_optional(db)
    .await?
    .ok_or_else(|| AppError::NotFound("Message not found or receipt handle mismatch".to_string()))?;

    let attempts: i32 = existing.get("attempts");
    let max_retries: i32 = existing.get("max_retries");
    let dlq_enabled: bool = existing.get("dlq_enabled");

    let send_to_dlq = req.force_dlq || (dlq_enabled && attempts >= max_retries);
    let next_status = if send_to_dlq { "dead_letter" } else { "ready" };
    let available_at = Utc::now() + chrono::Duration::seconds(req.delay_secs.clamp(0, 3600));

    let row = sqlx::query(
        r#"
        UPDATE queue_messages SET
            status = $2,
            last_error = $3,
            visibility_expires_at = NULL,
            receipt_handle = NULL,
            available_at = $4,
            updated_at = now()
        WHERE id = $1
        RETURNING *
        "#,
    )
    .bind(msg_id)
    .bind(next_status)
    .bind(req.error.as_deref())
    .bind(available_at)
    .fetch_one(db)
    .await?;

    Ok(map_msg(row))
}

pub async fn nack_message(
    State(state): State<AppState>,
    Path((name, id)): Path<(String, Uuid)>,
    headers: HeaderMap,
    body: Option<Json<NackReq>>,
) -> Result<Json<QueueMessageDto>, AppError> {
    let ns = extract_namespace(&headers);
    let req = body.map(|b| b.0).unwrap_or(NackReq {
        receipt_handle: None,
        error: None,
        delay_secs: 0,
        force_dlq: false,
    });
    let msg = nack_message_db(&state.db, &ns, &name, id, req).await?;
    Ok(Json(msg))
}

pub async fn list_messages(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
    Query(q): Query<ListMessagesQuery>,
) -> Result<Json<Vec<QueueMessageDto>>, AppError> {
    let ns = extract_namespace(&headers);
    let limit = q.limit.clamp(1, 200);
    let rows = sqlx::query(
        r#"
        SELECT m.*
        FROM queue_messages m
        JOIN message_queues q ON q.id = m.queue_id
        WHERE q.namespace = $1 AND q.name = $2
          AND ($3::text IS NULL OR m.status = $3)
        ORDER BY m.created_at DESC
        LIMIT $4
        "#,
    )
    .bind(&ns)
    .bind(name.trim().to_lowercase())
    .bind(q.status.as_deref().filter(|s| !s.is_empty()))
    .bind(limit)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(rows.into_iter().map(map_msg).collect()))
}

pub async fn replay_dlq(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let ns = extract_namespace(&headers);
    let res = sqlx::query(
        r#"
        UPDATE queue_messages m SET
            status = 'ready',
            attempts = 0,
            last_error = NULL,
            receipt_handle = NULL,
            available_at = now(),
            updated_at = now()
        FROM message_queues q
        WHERE m.queue_id = q.id AND q.namespace = $1 AND q.name = $2 AND m.status = 'dead_letter'
        "#,
    )
    .bind(&ns)
    .bind(name.trim().to_lowercase())
    .execute(&state.db)
    .await?;

    Ok(Json(serde_json::json!({
        "replayed": res.rows_affected(),
        "queue": name,
        "namespace": ns
    })))
}

pub async fn purge_queue(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let ns = extract_namespace(&headers);
    let res = sqlx::query(
        r#"
        DELETE FROM queue_messages m
        USING message_queues q
        WHERE m.queue_id = q.id AND q.namespace = $1 AND q.name = $2
        "#,
    )
    .bind(&ns)
    .bind(name.trim().to_lowercase())
    .execute(&state.db)
    .await?;

    Ok(Json(serde_json::json!({
        "purged": res.rows_affected(),
        "queue": name,
        "namespace": ns
    })))
}

pub async fn queue_sse_stream(
    State(state): State<AppState>,
    Path(name): Path<String>,
    headers: HeaderMap,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let ns = extract_namespace(&headers);
    let db = state.db.clone();
    let qname = name.trim().to_lowercase();

    let stream = futures::stream::unfold((db, ns, qname), |(db, ns, qname)| async move {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let row = sqlx::query(
            r#"
            SELECT
                COUNT(m.id) FILTER (WHERE m.status = 'ready')::bigint AS ready_count,
                COUNT(m.id) FILTER (WHERE m.status = 'inflight')::bigint AS inflight_count,
                COUNT(m.id) FILTER (WHERE m.status = 'acked')::bigint AS acked_count,
                COUNT(m.id) FILTER (WHERE m.status = 'dead_letter')::bigint AS dlq_count
            FROM message_queues q
            LEFT JOIN queue_messages m ON m.queue_id = q.id
            WHERE q.namespace = $1 AND q.name = $2
            "#,
        )
        .bind(&ns)
        .bind(&qname)
        .fetch_optional(&db)
        .await
        .ok()
        .flatten();

        let data = if let Some(r) = row {
            serde_json::json!({
                "queue": qname,
                "ready": r.get::<i64, _>("ready_count"),
                "inflight": r.get::<i64, _>("inflight_count"),
                "acked": r.get::<i64, _>("acked_count"),
                "dead_letter": r.get::<i64, _>("dlq_count"),
                "timestamp": Utc::now()
            })
        } else {
            serde_json::json!({ "queue": qname, "exists": false, "timestamp": Utc::now() })
        };

        let ev = Event::default().event("queue_stats").data(data.to_string());
        Some((Ok(ev), (db, ns, qname)))
    });

    Sse::new(stream).keep_alive(KeepAlive::default())
}

pub fn spawn_visibility_reaper(db: PgPool) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(5));
        loop {
            interval.tick().await;
            let _ = sqlx::query(
                r#"
                UPDATE queue_messages m SET
                    status = CASE
                        WHEN q.dlq_enabled AND m.attempts >= m.max_retries THEN 'dead_letter'
                        ELSE 'ready'
                    END,
                    receipt_handle = NULL,
                    visibility_expires_at = NULL,
                    last_error = COALESCE(m.last_error, 'visibility_timeout_expired'),
                    updated_at = now()
                FROM message_queues q
                WHERE m.queue_id = q.id
                  AND m.status = 'inflight'
                  AND m.visibility_expires_at IS NOT NULL
                  AND m.visibility_expires_at < now()
                "#,
            )
            .execute(&db)
            .await;
        }
    });
}
