use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::error::AppError;
use crate::routes::payloads::extract_namespace;
use crate::security::crypto::sha256_hex;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct ListItemsQuery {
    #[serde(default = "default_page")]
    pub page: i64,
    #[serde(default = "default_limit")]
    pub limit: i64,
    pub search: Option<String>,
    pub category: Option<String>,
    pub status: Option<String>,
    #[serde(default = "default_sort_by")]
    pub sort_by: String,
    #[serde(default = "default_sort_dir")]
    pub sort_dir: String,
}

fn default_page() -> i64 {
    1
}
fn default_limit() -> i64 {
    15
}
fn default_sort_by() -> String {
    "created_at".to_string()
}
fn default_sort_dir() -> String {
    "desc".to_string()
}

#[derive(Deserialize)]
pub struct CreateItemReq {
    pub title: String,
    #[serde(default = "default_cat")]
    pub category: String,
    #[serde(default = "default_status")]
    pub status: String,
    #[serde(default = "default_prio")]
    pub priority: i32,
    #[serde(default)]
    pub amount: f64,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub metadata: serde_json::Value,
}

fn default_cat() -> String {
    "general".to_string()
}
fn default_status() -> String {
    "active".to_string()
}
fn default_prio() -> i32 {
    3
}

#[derive(Deserialize)]
pub struct PatchItemReq {
    pub title: Option<String>,
    pub category: Option<String>,
    pub status: Option<String>,
    pub priority: Option<i32>,
    pub amount: Option<f64>,
    pub tags: Option<Vec<String>>,
    pub metadata: Option<serde_json::Value>,
}

#[derive(Deserialize)]
pub struct BulkDeleteReq {
    pub ids: Vec<Uuid>,
}

#[derive(Serialize)]
pub struct ItemDto {
    pub id: Uuid,
    pub namespace: String,
    pub title: String,
    pub category: String,
    pub status: String,
    pub priority: i32,
    pub amount: f64,
    pub tags: Vec<String>,
    pub metadata: serde_json::Value,
    pub etag: String,
    pub created_at: chrono::DateTime<Utc>,
    pub updated_at: chrono::DateTime<Utc>,
}

fn map_item(r: sqlx::postgres::PgRow) -> ItemDto {
    ItemDto {
        id: r.get("id"),
        namespace: r.get("namespace"),
        title: r.get("title"),
        category: r.get("category"),
        status: r.get("status"),
        priority: r.get("priority"),
        amount: r.get("amount"),
        tags: r.get("tags"),
        metadata: r.get("metadata"),
        etag: r.get("etag"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

pub async fn list_items(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<ListItemsQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let ns = extract_namespace(&headers);
    let page = q.page.max(1);
    let limit = q.limit.clamp(1, 100);
    let offset = (page - 1) * limit;
    let search = q.search.map(|s| format!("%{}%", s.trim().to_lowercase()));

    let sort_col = match q.sort_by.as_str() {
        "title" => "title",
        "category" => "category",
        "status" => "status",
        "priority" => "priority",
        "amount" => "amount",
        "updated_at" => "updated_at",
        _ => "created_at",
    };
    let sort_dir = if q.sort_dir.eq_ignore_ascii_case("asc") {
        "ASC"
    } else {
        "DESC"
    };

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM test_items
        WHERE namespace = $1
          AND ($2::text IS NULL OR LOWER(title) LIKE $2)
          AND ($3::text IS NULL OR category = $3)
          AND ($4::text IS NULL OR status = $4)
        "#,
    )
    .bind(&ns)
    .bind(&search)
    .bind(&q.category)
    .bind(&q.status)
    .fetch_one(&state.db)
    .await?;

    let sql = format!(
        r#"
        SELECT * FROM test_items
        WHERE namespace = $1
          AND ($2::text IS NULL OR LOWER(title) LIKE $2)
          AND ($3::text IS NULL OR category = $3)
          AND ($4::text IS NULL OR status = $4)
        ORDER BY {sort_col} {sort_dir}
        LIMIT $5 OFFSET $6
        "#
    );

    let rows = sqlx::query(&sql)
        .bind(&ns)
        .bind(&search)
        .bind(&q.category)
        .bind(&q.status)
        .bind(limit)
        .bind(offset)
        .fetch_all(&state.db)
        .await?;

    let items: Vec<ItemDto> = rows.into_iter().map(map_item).collect();
    let total_pages = ((total as f64) / (limit as f64)).ceil() as i64;

    Ok(Json(serde_json::json!({
        "namespace": ns,
        "page": page,
        "limit": limit,
        "total": total,
        "total_pages": total_pages.max(1),
        "items": items
    })))
}

pub async fn create_item(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateItemReq>,
) -> Result<Response, AppError> {
    let ns = extract_namespace(&headers);
    let idempotency_key = headers
        .get("idempotency-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    if let Some(ref ikey) = idempotency_key
        && let Some(cached) = sqlx::query(
            "SELECT status_code, response_body FROM idempotency_keys WHERE key = $1 AND namespace = $2 AND method = 'POST' AND path = '/api/v1/items'",
        )
        .bind(ikey)
        .bind(&ns)
        .fetch_optional(&state.db)
        .await?
    {
        let code: i32 = cached.get("status_code");
        let body: serde_json::Value = cached.get("response_body");
        let mut res = (
            StatusCode::from_u16(code as u16).unwrap_or(StatusCode::CREATED),
            Json(body),
        )
            .into_response();
        res.headers_mut()
            .insert("x-idempotent-replayed", HeaderValue::from_static("true"));
        return Ok(res);
    }

    if req.title.trim().is_empty() {
        return Err(AppError::BadRequest("Title is required".to_string()));
    }

    let etag = format!(
        "\"{}\"",
        &sha256_hex(format!("{}-{}", req.title, Utc::now().timestamp_nanos_opt().unwrap_or(0)).as_bytes())[..16]
    );

    let row = sqlx::query(
        r#"
        INSERT INTO test_items (namespace, title, category, status, priority, amount, tags, metadata, etag)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING *
        "#,
    )
    .bind(&ns)
    .bind(req.title.trim())
    .bind(&req.category)
    .bind(&req.status)
    .bind(req.priority.clamp(1, 5))
    .bind(req.amount)
    .bind(&req.tags)
    .bind(&req.metadata)
    .bind(&etag)
    .fetch_one(&state.db)
    .await?;

    let dto = map_item(row);
    let body_json = serde_json::to_value(&dto).unwrap_or_default();

    if let Some(ikey) = idempotency_key {
        let _ = sqlx::query(
            "INSERT INTO idempotency_keys (key, namespace, method, path, status_code, response_body) VALUES ($1, $2, 'POST', '/api/v1/items', 201, $3) ON CONFLICT DO NOTHING",
        )
        .bind(ikey)
        .bind(&ns)
        .bind(&body_json)
        .execute(&state.db)
        .await;
    }

    let mut res = (StatusCode::CREATED, Json(dto)).into_response();
    if let Ok(hv) = HeaderValue::from_str(&etag) {
        res.headers_mut().insert(header::ETAG, hv);
    }
    Ok(res)
}

pub async fn get_item(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Response, AppError> {
    let row = sqlx::query("SELECT * FROM test_items WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::NotFound("Item not found".to_string()))?;

    let dto = map_item(row);
    let mut res = Json(&dto).into_response();
    if let Ok(hv) = HeaderValue::from_str(&dto.etag) {
        res.headers_mut().insert(header::ETAG, hv);
    }
    Ok(res)
}

pub async fn update_item(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<CreateItemReq>,
) -> Result<Response, AppError> {
    let existing = sqlx::query("SELECT etag FROM test_items WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::NotFound("Item not found".to_string()))?;
    let current_etag: String = existing.get("etag");

    if let Some(if_match) = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok())
        && if_match != "*"
        && if_match != current_etag
    {
        return Err(AppError::PreconditionFailed(format!(
            "ETag mismatch: expected {current_etag}, got {if_match}"
        )));
    }

    let new_etag = format!(
        "\"{}\"",
        &sha256_hex(format!("{}-{}", req.title, Utc::now().timestamp_nanos_opt().unwrap_or(0)).as_bytes())[..16]
    );

    let row = sqlx::query(
        r#"
        UPDATE test_items SET
            title = $2,
            category = $3,
            status = $4,
            priority = $5,
            amount = $6,
            tags = $7,
            metadata = $8,
            etag = $9,
            updated_at = now()
        WHERE id = $1
        RETURNING *
        "#,
    )
    .bind(id)
    .bind(req.title.trim())
    .bind(&req.category)
    .bind(&req.status)
    .bind(req.priority.clamp(1, 5))
    .bind(req.amount)
    .bind(&req.tags)
    .bind(&req.metadata)
    .bind(&new_etag)
    .fetch_one(&state.db)
    .await?;

    let dto = map_item(row);
    let mut res = Json(&dto).into_response();
    if let Ok(hv) = HeaderValue::from_str(&dto.etag) {
        res.headers_mut().insert(header::ETAG, hv);
    }
    Ok(res)
}

pub async fn patch_item(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<PatchItemReq>,
) -> Result<Response, AppError> {
    let existing = sqlx::query("SELECT * FROM test_items WHERE id = $1")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::NotFound("Item not found".to_string()))?;
    let item = map_item(existing);

    if let Some(if_match) = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok())
        && if_match != "*"
        && if_match != item.etag
    {
        return Err(AppError::PreconditionFailed(format!(
            "ETag mismatch: expected {}, got {if_match}",
            item.etag
        )));
    }

    let title = req.title.unwrap_or(item.title);
    let category = req.category.unwrap_or(item.category);
    let status = req.status.unwrap_or(item.status);
    let priority = req.priority.unwrap_or(item.priority).clamp(1, 5);
    let amount = req.amount.unwrap_or(item.amount);
    let tags = req.tags.unwrap_or(item.tags);
    let metadata = req.metadata.unwrap_or(item.metadata);
    let new_etag = format!(
        "\"{}\"",
        &sha256_hex(format!("{title}-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)).as_bytes())[..16]
    );

    let row = sqlx::query(
        r#"
        UPDATE test_items SET
            title = $2,
            category = $3,
            status = $4,
            priority = $5,
            amount = $6,
            tags = $7,
            metadata = $8,
            etag = $9,
            updated_at = now()
        WHERE id = $1
        RETURNING *
        "#,
    )
    .bind(id)
    .bind(title)
    .bind(category)
    .bind(status)
    .bind(priority)
    .bind(amount)
    .bind(tags)
    .bind(metadata)
    .bind(&new_etag)
    .fetch_one(&state.db)
    .await?;

    let dto = map_item(row);
    let mut res = Json(&dto).into_response();
    if let Ok(hv) = HeaderValue::from_str(&dto.etag) {
        res.headers_mut().insert(header::ETAG, hv);
    }
    Ok(res)
}

pub async fn delete_item(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let res = sqlx::query("DELETE FROM test_items WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Item not found".to_string()));
    }
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

pub async fn bulk_delete_items(
    State(state): State<AppState>,
    Json(req): Json<BulkDeleteReq>,
) -> Result<Json<serde_json::Value>, AppError> {
    let res = sqlx::query("DELETE FROM test_items WHERE id = ANY($1)")
        .bind(&req.ids)
        .execute(&state.db)
        .await?;
    Ok(Json(serde_json::json!({
        "deleted_count": res.rows_affected()
    })))
}

pub async fn seed_items(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let ns = extract_namespace(&headers);
    let samples = vec![
        ("Checkout API Latency Audit", "performance", "active", 1, 249.99, vec!["k6", "api"]),
        ("Playwright Auth Flow Suite", "e2e", "active", 2, 0.0, vec!["ui", "oauth"]),
        ("XML Schema Validation Job", "integration", "paused", 3, 99.50, vec!["xml", "rest"]),
        ("Binary Upload Checksum Test", "storage", "completed", 2, 19.0, vec!["binary", "multipart"]),
        ("HMAC Webhook Replay Guard", "security", "active", 1, 500.0, vec!["hmac", "security"]),
        ("Pagination & Sorting Regression", "e2e", "completed", 4, 42.25, vec!["table", "ui"]),
        ("OAuth2 PKCE Consent Verification", "security", "active", 1, 150.0, vec!["oauth2", "pkce"]),
        ("Rate Limit Burst Spike Test", "performance", "paused", 2, 85.0, vec!["load", "chaos"]),
    ];

    for (title, cat, status, prio, amount, tags) in samples {
        let etag = format!("\"{}\"", &sha256_hex(title.as_bytes())[..16]);
        let tags_vec: Vec<String> = tags.into_iter().map(String::from).collect();
        sqlx::query(
            r#"
            INSERT INTO test_items (namespace, title, category, status, priority, amount, tags, metadata, etag)
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
            "#,
        )
        .bind(&ns)
        .bind(title)
        .bind(cat)
        .bind(status)
        .bind(prio)
        .bind(amount)
        .bind(&tags_vec)
        .bind(serde_json::json!({ "seeded": true }))
        .bind(&etag)
        .execute(&state.db)
        .await?;
    }

    Ok(Json(serde_json::json!({ "seeded": 8, "namespace": ns })))
}
