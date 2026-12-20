use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use chrono::Utc;
use serde::Deserialize;
use sqlx::Row;

use crate::error::AppError;
use crate::routes::payloads::extract_namespace;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct LogsQuery {
    pub namespace: Option<String>,
    #[serde(default = "default_limit")]
    pub limit: i64,
}

fn default_limit() -> i64 {
    50
}

pub async fn list_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<LogsQuery>,
) -> Result<Json<Vec<serde_json::Value>>, AppError> {
    let ns = q.namespace.unwrap_or_else(|| extract_namespace(&headers));
    let limit = q.limit.clamp(1, 200);
    let rows = sqlx::query(
        r#"
        SELECT id, namespace, request_id, method, path, query_string, auth_scheme, content_type, status_code, duration_ms, remote_ip, created_at
        FROM request_audit_logs
        WHERE namespace = $1
        ORDER BY id DESC
        LIMIT $2
        "#,
    )
    .bind(&ns)
    .bind(limit)
    .fetch_all(&state.db)
    .await?;

    let list = rows
        .into_iter()
        .map(|r| {
            serde_json::json!({
                "id": r.get::<i64, _>("id"),
                "namespace": r.get::<String, _>("namespace"),
                "request_id": r.get::<String, _>("request_id"),
                "method": r.get::<String, _>("method"),
                "path": r.get::<String, _>("path"),
                "query_string": r.get::<String, _>("query_string"),
                "auth_scheme": r.get::<String, _>("auth_scheme"),
                "content_type": r.get::<Option<String>, _>("content_type"),
                "status_code": r.get::<i32, _>("status_code"),
                "duration_ms": r.get::<f64, _>("duration_ms"),
                "remote_ip": r.get::<Option<String>, _>("remote_ip"),
                "created_at": r.get::<chrono::DateTime<Utc>, _>("created_at")
            })
        })
        .collect();
    Ok(Json(list))
}

pub async fn clear_logs(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<LogsQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let ns = q.namespace.unwrap_or_else(|| extract_namespace(&headers));
    let res = sqlx::query("DELETE FROM request_audit_logs WHERE namespace = $1")
        .bind(&ns)
        .execute(&state.db)
        .await?;
    Ok(Json(serde_json::json!({
        "cleared": res.rows_affected(),
        "namespace": ns
    })))
}

pub async fn summary(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(q): Query<LogsQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    let ns = q.namespace.unwrap_or_else(|| extract_namespace(&headers));

    let stats = sqlx::query(
        r#"
        SELECT
            COUNT(*)::bigint AS total,
            COUNT(*) FILTER (WHERE status_code >= 400)::bigint AS errors,
            COALESCE(AVG(duration_ms), 0)::double precision AS avg_ms,
            COALESCE(PERCENTILE_CONT(0.95) WITHIN GROUP (ORDER BY duration_ms), 0)::double precision AS p95_ms
        FROM request_audit_logs
        WHERE namespace = $1
        "#,
    )
    .bind(&ns)
    .fetch_one(&state.db)
    .await?;

    let by_method = sqlx::query(
        "SELECT method, COUNT(*)::bigint AS cnt FROM request_audit_logs WHERE namespace = $1 GROUP BY method ORDER BY cnt DESC",
    )
    .bind(&ns)
    .fetch_all(&state.db)
    .await?;

    let methods_map: serde_json::Map<String, serde_json::Value> = by_method
        .into_iter()
        .map(|r| {
            (
                r.get::<String, _>("method"),
                serde_json::json!(r.get::<i64, _>("cnt")),
            )
        })
        .collect();

    Ok(Json(serde_json::json!({
        "namespace": ns,
        "total_requests": stats.get::<i64, _>("total"),
        "error_requests": stats.get::<i64, _>("errors"),
        "avg_latency_ms": stats.get::<f64, _>("avg_ms"),
        "p95_latency_ms": stats.get::<f64, _>("p95_ms"),
        "by_method": methods_map
    })))
}

pub async fn purge_namespace(
    State(state): State<AppState>,
    Path(namespace): Path<String>,
) -> Result<Json<serde_json::Value>, AppError> {
    let mut tx = state.db.begin().await?;
    sqlx::query("DELETE FROM dynamic_records WHERE namespace = $1")
        .bind(&namespace)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM dynamic_endpoints WHERE namespace = $1")
        .bind(&namespace)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM test_items WHERE namespace = $1")
        .bind(&namespace)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM uploaded_files WHERE namespace = $1")
        .bind(&namespace)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM idempotency_keys WHERE namespace = $1")
        .bind(&namespace)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM message_queues WHERE namespace = $1")
        .bind(&namespace)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM webhook_subscriptions WHERE namespace = $1")
        .bind(&namespace)
        .execute(&mut *tx)
        .await?;
    sqlx::query("DELETE FROM request_audit_logs WHERE namespace = $1")
        .bind(&namespace)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;

    Ok(Json(serde_json::json!({
        "purged": true,
        "namespace": namespace
    })))
}
