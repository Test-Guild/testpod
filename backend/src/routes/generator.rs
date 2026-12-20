use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::auth::authenticate_request;
use crate::error::AppError;
use crate::routes::payloads::{
    extract_namespace, format_response_by_type, parse_payload_by_content_type,
    resolve_output_format,
};
use crate::security::crypto::sha256_hex;
use crate::state::AppState;

#[derive(Deserialize)]
pub struct UpsertEndpointReq {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_methods")]
    pub allowed_methods: Vec<String>,
    #[serde(default = "default_auth_type")]
    pub auth_type: String,
    #[serde(default = "default_content_types")]
    pub accepted_content_types: Vec<String>,
    #[serde(default = "default_response_format")]
    pub response_format: String,
    #[serde(default = "default_status_code")]
    pub status_code: i32,
    #[serde(default = "default_json_obj")]
    pub response_headers: serde_json::Value,
    #[serde(default = "default_template")]
    pub response_template: serde_json::Value,
    #[serde(default)]
    pub latency_ms: i32,
    #[serde(default)]
    pub stateful_crud: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

fn default_methods() -> Vec<String> {
    vec![
        "GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "HEAD", "TRACE",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}
fn default_auth_type() -> String {
    "none".to_string()
}
fn default_content_types() -> Vec<String> {
    vec![
        "application/json",
        "application/xml",
        "text/xml",
        "text/plain",
        "multipart/form-data",
        "application/octet-stream",
        "application/x-www-form-urlencoded",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}
fn default_response_format() -> String {
    "json".to_string()
}
fn default_status_code() -> i32 {
    200
}
fn default_json_obj() -> serde_json::Value {
    serde_json::json!({})
}
fn default_template() -> serde_json::Value {
    serde_json::json!({ "message": "Dynamic endpoint response", "ok": true })
}
fn default_true() -> bool {
    true
}

#[derive(Serialize)]
pub struct DynamicEndpointDto {
    pub id: Uuid,
    pub namespace: String,
    pub slug: String,
    pub mock_url: String,
    pub name: String,
    pub description: String,
    pub allowed_methods: Vec<String>,
    pub auth_type: String,
    pub accepted_content_types: Vec<String>,
    pub response_format: String,
    pub status_code: i32,
    pub response_headers: serde_json::Value,
    pub response_template: serde_json::Value,
    pub latency_ms: i32,
    pub stateful_crud: bool,
    pub enabled: bool,
    pub created_at: chrono::DateTime<Utc>,
    pub updated_at: chrono::DateTime<Utc>,
}

fn row_to_dto(r: sqlx::postgres::PgRow) -> DynamicEndpointDto {
    let ns: String = r.get("namespace");
    let slug: String = r.get("slug");
    let mock_url = format!("/mock/{ns}/{slug}");
    DynamicEndpointDto {
        id: r.get("id"),
        namespace: ns,
        slug,
        mock_url,
        name: r.get("name"),
        description: r.get("description"),
        allowed_methods: r.get("allowed_methods"),
        auth_type: r.get("auth_type"),
        accepted_content_types: r.get("accepted_content_types"),
        response_format: r.get("response_format"),
        status_code: r.get("status_code"),
        response_headers: r.get("response_headers"),
        response_template: r.get("response_template"),
        latency_ms: r.get("latency_ms"),
        stateful_crud: r.get("stateful_crud"),
        enabled: r.get("enabled"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

pub async fn list_endpoints(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<DynamicEndpointDto>>, AppError> {
    let ns = extract_namespace(&headers);
    let rows = sqlx::query(
        "SELECT * FROM dynamic_endpoints WHERE namespace = $1 ORDER BY updated_at DESC",
    )
    .bind(&ns)
    .fetch_all(&state.db)
    .await?;
    Ok(Json(rows.into_iter().map(row_to_dto).collect()))
}

pub async fn create_endpoint(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<UpsertEndpointReq>,
) -> Result<(StatusCode, Json<DynamicEndpointDto>), AppError> {
    let ns = extract_namespace(&headers);
    let clean_slug = req.slug.trim().trim_matches('/').to_string();
    if clean_slug.is_empty() {
        return Err(AppError::BadRequest("Endpoint slug cannot be empty".to_string()));
    }
    let methods: Vec<String> = req
        .allowed_methods
        .iter()
        .map(|m| m.trim().to_uppercase())
        .filter(|m| !m.is_empty())
        .collect();

    let row = sqlx::query(
        r#"
        INSERT INTO dynamic_endpoints
            (namespace, slug, name, description, allowed_methods, auth_type, accepted_content_types,
             response_format, status_code, response_headers, response_template, latency_ms, stateful_crud, enabled)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        ON CONFLICT (namespace, slug) DO UPDATE SET
            name = EXCLUDED.name,
            description = EXCLUDED.description,
            allowed_methods = EXCLUDED.allowed_methods,
            auth_type = EXCLUDED.auth_type,
            accepted_content_types = EXCLUDED.accepted_content_types,
            response_format = EXCLUDED.response_format,
            status_code = EXCLUDED.status_code,
            response_headers = EXCLUDED.response_headers,
            response_template = EXCLUDED.response_template,
            latency_ms = EXCLUDED.latency_ms,
            stateful_crud = EXCLUDED.stateful_crud,
            enabled = EXCLUDED.enabled,
            updated_at = now()
        RETURNING *
        "#,
    )
    .bind(&ns)
    .bind(&clean_slug)
    .bind(req.name.trim())
    .bind(&req.description)
    .bind(&methods)
    .bind(&req.auth_type)
    .bind(&req.accepted_content_types)
    .bind(&req.response_format)
    .bind(req.status_code.clamp(100, 599))
    .bind(&req.response_headers)
    .bind(&req.response_template)
    .bind(req.latency_ms.clamp(0, 15_000))
    .bind(req.stateful_crud)
    .bind(req.enabled)
    .fetch_one(&state.db)
    .await?;

    Ok((StatusCode::CREATED, Json(row_to_dto(row))))
}

pub async fn update_endpoint(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpsertEndpointReq>,
) -> Result<Json<DynamicEndpointDto>, AppError> {
    let clean_slug = req.slug.trim().trim_matches('/').to_string();
    let methods: Vec<String> = req
        .allowed_methods
        .iter()
        .map(|m| m.trim().to_uppercase())
        .filter(|m| !m.is_empty())
        .collect();

    let row = sqlx::query(
        r#"
        UPDATE dynamic_endpoints SET
            slug = $2,
            name = $3,
            description = $4,
            allowed_methods = $5,
            auth_type = $6,
            accepted_content_types = $7,
            response_format = $8,
            status_code = $9,
            response_headers = $10,
            response_template = $11,
            latency_ms = $12,
            stateful_crud = $13,
            enabled = $14,
            updated_at = now()
        WHERE id = $1
        RETURNING *
        "#,
    )
    .bind(id)
    .bind(&clean_slug)
    .bind(req.name.trim())
    .bind(&req.description)
    .bind(&methods)
    .bind(&req.auth_type)
    .bind(&req.accepted_content_types)
    .bind(&req.response_format)
    .bind(req.status_code.clamp(100, 599))
    .bind(&req.response_headers)
    .bind(&req.response_template)
    .bind(req.latency_ms.clamp(0, 15_000))
    .bind(req.stateful_crud)
    .bind(req.enabled)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Dynamic endpoint not found".to_string()))?;

    Ok(Json(row_to_dto(row)))
}

pub async fn delete_endpoint(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let res = sqlx::query("DELETE FROM dynamic_endpoints WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Dynamic endpoint not found".to_string()));
    }
    Ok(Json(serde_json::json!({ "deleted": true, "id": id })))
}

pub async fn list_endpoint_records(
    State(state): State<AppState>,
    Path(id): Path<Uuid>,
) -> Result<Json<Vec<serde_json::Value>>, AppError> {
    let rows = sqlx::query(
        "SELECT id, payload, content_type, etag, created_at, updated_at FROM dynamic_records WHERE endpoint_id = $1 ORDER BY created_at DESC LIMIT 200",
    )
    .bind(id)
    .fetch_all(&state.db)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| {
            serde_json::json!({
                "id": r.get::<Uuid, _>("id"),
                "payload": r.get::<serde_json::Value, _>("payload"),
                "content_type": r.get::<String, _>("content_type"),
                "etag": r.get::<String, _>("etag"),
                "created_at": r.get::<chrono::DateTime<Utc>, _>("created_at"),
                "updated_at": r.get::<chrono::DateTime<Utc>, _>("updated_at")
            })
        })
        .collect();
    Ok(Json(items))
}

pub async fn dispatch_mock(
    State(state): State<AppState>,
    Path((namespace, raw_slug)): Path<(String, String)>,
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Result<Response, AppError> {
    state.metrics.dynamic_mock_hits.fetch_add(1, Ordering::Relaxed);
    let clean_slug = raw_slug.trim_matches('/').to_string();

    // Try exact slug match first, then check if trailing segment is a record UUID for stateful CRUD
    let mut record_id_opt: Option<Uuid> = None;
    let endpoint_row = match sqlx::query(
        "SELECT * FROM dynamic_endpoints WHERE namespace = $1 AND slug = $2",
    )
    .bind(&namespace)
    .bind(&clean_slug)
    .fetch_optional(&state.db)
    .await?
    {
        Some(row) => row,
        None => {
            if let Some((parent, tail)) = clean_slug.rsplit_once('/')
                && let Ok(rec_id) = Uuid::parse_str(tail)
                && let Some(parent_row) = sqlx::query(
                    "SELECT * FROM dynamic_endpoints WHERE namespace = $1 AND slug = $2 AND stateful_crud = true",
                )
                .bind(&namespace)
                .bind(parent)
                .fetch_optional(&state.db)
                .await?
            {
                record_id_opt = Some(rec_id);
                parent_row
            } else {
                return Err(AppError::NotFound(format!(
                    "No dynamic endpoint registered at /mock/{namespace}/{clean_slug}"
                )));
            }
        }
    };

    let ep = row_to_dto(endpoint_row);
    if !ep.enabled {
        return Err(AppError::NotFound("Dynamic endpoint is disabled".to_string()));
    }

    // Check allowed methods
    let method_str = method.as_str().to_uppercase();
    if method == Method::OPTIONS {
        let mut res = StatusCode::NO_CONTENT.into_response();
        if let Ok(hv) = HeaderValue::from_str(&ep.allowed_methods.join(", ")) {
            res.headers_mut().insert(header::ALLOW, hv);
        }
        return Ok(res);
    }

    if !ep.allowed_methods.iter().any(|m| m == &method_str) {
        return Err(AppError::MethodNotAllowed(format!(
            "Method {method_str} not allowed on this endpoint. Allowed: {}",
            ep.allowed_methods.join(", ")
        )));
    }

    // Authenticate
    let pq = uri.path_and_query().map(|x| x.as_str()).unwrap_or("/");
    let query_str = uri.query().unwrap_or("");
    let auth_ctx = authenticate_request(
        &state,
        &ep.auth_type,
        &method,
        pq,
        &headers,
        query_str,
        &body,
    )
    .await?;

    // Validate Content-Type when body is present
    let req_ct = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_lowercase();
    if !body.is_empty() && !ep.accepted_content_types.is_empty() {
        let ct_base = req_ct.split(';').next().unwrap_or("").trim();
        let allowed = ep
            .accepted_content_types
            .iter()
            .any(|a| a.eq_ignore_ascii_case(ct_base) || ct_base.starts_with(&a.to_lowercase()));
        if !allowed && !ct_base.is_empty() {
            return Err(AppError::UnsupportedMediaType(format!(
                "Content-Type '{ct_base}' not accepted. Allowed: {}",
                ep.accepted_content_types.join(", ")
            )));
        }
    }

    // Simulated latency
    if ep.latency_ms > 0 {
        tokio::time::sleep(Duration::from_millis(ep.latency_ms as u64)).await;
    }

    // Safe HTTP TRACE handling
    if method == Method::TRACE {
        let mut trace_text = format!("TRACE {} HTTP/1.1\r\n", uri);
        for (k, v) in headers.iter() {
            let val = if k.as_str().eq_ignore_ascii_case("authorization")
                || k.as_str().eq_ignore_ascii_case("cookie")
            {
                "[REDACTED]"
            } else {
                v.to_str().unwrap_or("<binary>")
            };
            trace_text.push_str(&format!("{}: {}\r\n", k.as_str(), val));
        }
        let mut res = (StatusCode::OK, trace_text).into_response();
        res.headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static("message/http"));
        return Ok(res);
    }

    // Stateful CRUD mode backed by PostgreSQL
    if ep.stateful_crud {
        let mut res = handle_stateful_crud(
            &state,
            &ep,
            &method,
            record_id_opt,
            &req_ct,
            &headers,
            &body,
        )
        .await?;
        apply_custom_headers(&mut res, &ep.response_headers);
        return Ok(res);
    }

    // Stateless / Echo / Template mode
    let parsed_body = if req_ct.starts_with("multipart/form-data") {
        serde_json::json!({
            "multipart_bytes": body.len(),
            "sha256": sha256_hex(&body),
            "note": "Multipart payload accepted"
        })
    } else {
        parse_payload_by_content_type(
            if req_ct.is_empty() { "application/octet-stream" } else { &req_ct },
            &body,
        )?
    };

    let out_fmt = if ep.response_format == "echo" {
        resolve_output_format(&headers, None)
    } else {
        ep.response_format.clone()
    };

    let response_payload = if ep.response_format == "echo" {
        serde_json::json!({
            "endpoint": ep.name,
            "namespace": ep.namespace,
            "slug": ep.slug,
            "method": method_str,
            "auth": auth_ctx,
            "received_content_type": req_ct,
            "payload": parsed_body,
            "body_size_bytes": body.len(),
            "timestamp": Utc::now()
        })
    } else {
        serde_json::json!({
            "template": ep.response_template,
            "endpoint": ep.slug,
            "namespace": ep.namespace,
            "method": method_str,
            "auth_scheme": auth_ctx.scheme,
            "received_payload": parsed_body,
            "timestamp": Utc::now()
        })
    };

    let status = StatusCode::from_u16(ep.status_code as u16).unwrap_or(StatusCode::OK);
    let mut res = if method == Method::HEAD || status == StatusCode::NO_CONTENT {
        status.into_response()
    } else {
        format_response_by_type(status, &out_fmt, &response_payload)
    };
    apply_custom_headers(&mut res, &ep.response_headers);
    Ok(res)
}

async fn handle_stateful_crud(
    state: &AppState,
    ep: &DynamicEndpointDto,
    method: &Method,
    record_id: Option<Uuid>,
    req_ct: &str,
    headers: &HeaderMap,
    body: &[u8],
) -> Result<Response, AppError> {
    match *method {
        Method::GET | Method::HEAD => {
            if let Some(rid) = record_id {
                let row = sqlx::query(
                    "SELECT id, payload, content_type, etag, created_at, updated_at FROM dynamic_records WHERE id = $1 AND endpoint_id = $2",
                )
                .bind(rid)
                .bind(ep.id)
                .fetch_optional(&state.db)
                .await?
                .ok_or_else(|| AppError::NotFound("Record not found".to_string()))?;
                let etag: String = row.get("etag");
                let data = serde_json::json!({
                    "id": row.get::<Uuid, _>("id"),
                    "payload": row.get::<serde_json::Value, _>("payload"),
                    "content_type": row.get::<String, _>("content_type"),
                    "etag": etag,
                    "created_at": row.get::<chrono::DateTime<Utc>, _>("created_at"),
                    "updated_at": row.get::<chrono::DateTime<Utc>, _>("updated_at")
                });
                let mut res = if *method == Method::HEAD {
                    StatusCode::OK.into_response()
                } else {
                    format_response_by_type(StatusCode::OK, &ep.response_format, &data)
                };
                if let Ok(hv) = HeaderValue::from_str(&etag) {
                    res.headers_mut().insert(header::ETAG, hv);
                }
                Ok(res)
            } else {
                let rows = sqlx::query(
                    "SELECT id, payload, content_type, etag, created_at, updated_at FROM dynamic_records WHERE endpoint_id = $1 ORDER BY created_at DESC LIMIT 200",
                )
                .bind(ep.id)
                .fetch_all(&state.db)
                .await?;
                let items: Vec<serde_json::Value> = rows
                    .into_iter()
                    .map(|r| {
                        serde_json::json!({
                            "id": r.get::<Uuid, _>("id"),
                            "payload": r.get::<serde_json::Value, _>("payload"),
                            "etag": r.get::<String, _>("etag"),
                            "created_at": r.get::<chrono::DateTime<Utc>, _>("created_at")
                        })
                    })
                    .collect();
                let data = serde_json::json!({
                    "endpoint": ep.slug,
                    "count": items.len(),
                    "records": items
                });
                if *method == Method::HEAD {
                    Ok(StatusCode::OK.into_response())
                } else {
                    Ok(format_response_by_type(StatusCode::OK, &ep.response_format, &data))
                }
            }
        }
        Method::POST => {
            let parsed = parse_payload_by_content_type(
                if req_ct.is_empty() { "application/json" } else { req_ct },
                body,
            )?;
            let etag = format!("\"{}\"", &sha256_hex(body)[..16]);
            let row = sqlx::query(
                r#"
                INSERT INTO dynamic_records (endpoint_id, namespace, payload, raw_body, content_type, etag)
                VALUES ($1, $2, $3, $4, $5, $6)
                RETURNING id, created_at
                "#,
            )
            .bind(ep.id)
            .bind(&ep.namespace)
            .bind(&parsed)
            .bind(body)
            .bind(if req_ct.is_empty() { "application/json" } else { req_ct })
            .bind(&etag)
            .fetch_one(&state.db)
            .await?;

            let rid: Uuid = row.get("id");
            let data = serde_json::json!({
                "id": rid,
                "etag": etag,
                "payload": parsed,
                "created_at": row.get::<chrono::DateTime<Utc>, _>("created_at")
            });
            let mut res = format_response_by_type(StatusCode::CREATED, &ep.response_format, &data);
            if let Ok(hv) = HeaderValue::from_str(&etag) {
                res.headers_mut().insert(header::ETAG, hv);
            }
            Ok(res)
        }
        Method::PUT | Method::PATCH => {
            let rid = record_id.ok_or_else(|| {
                AppError::BadRequest("Append /{record_id} to URL for PUT/PATCH".to_string())
            })?;
            let existing = sqlx::query(
                "SELECT payload, etag FROM dynamic_records WHERE id = $1 AND endpoint_id = $2",
            )
            .bind(rid)
            .bind(ep.id)
            .fetch_optional(&state.db)
            .await?
            .ok_or_else(|| AppError::NotFound("Record not found".to_string()))?;

            let current_etag: String = existing.get("etag");
            if let Some(if_match) = headers.get(header::IF_MATCH).and_then(|v| v.to_str().ok())
                && if_match != "*"
                && if_match != current_etag
            {
                return Err(AppError::PreconditionFailed(format!(
                    "ETag mismatch: expected {current_etag}, got {if_match}"
                )));
            }

            let incoming = parse_payload_by_content_type(
                if req_ct.is_empty() { "application/json" } else { req_ct },
                body,
            )?;
            let final_payload = if *method == Method::PATCH {
                let mut base = existing.get::<serde_json::Value, _>("payload");
                if let (Some(base_obj), Some(inc_obj)) = (base.as_object_mut(), incoming.as_object()) {
                    for (k, v) in inc_obj {
                        base_obj.insert(k.clone(), v.clone());
                    }
                    base
                } else {
                    incoming
                }
            } else {
                incoming
            };

            let new_etag = format!("\"{}\"", &sha256_hex(final_payload.to_string().as_bytes())[..16]);
            sqlx::query(
                "UPDATE dynamic_records SET payload = $1, raw_body = $2, etag = $3, updated_at = now() WHERE id = $4",
            )
            .bind(&final_payload)
            .bind(body)
            .bind(&new_etag)
            .bind(rid)
            .execute(&state.db)
            .await?;

            let data = serde_json::json!({
                "id": rid,
                "etag": new_etag,
                "payload": final_payload,
                "updated": true
            });
            let mut res = format_response_by_type(StatusCode::OK, &ep.response_format, &data);
            if let Ok(hv) = HeaderValue::from_str(&new_etag) {
                res.headers_mut().insert(header::ETAG, hv);
            }
            Ok(res)
        }
        Method::DELETE => {
            let rid = record_id.ok_or_else(|| {
                AppError::BadRequest("Append /{record_id} to URL for DELETE".to_string())
            })?;
            let res = sqlx::query("DELETE FROM dynamic_records WHERE id = $1 AND endpoint_id = $2")
                .bind(rid)
                .bind(ep.id)
                .execute(&state.db)
                .await?;
            if res.rows_affected() == 0 {
                return Err(AppError::NotFound("Record not found".to_string()));
            }
            Ok(format_response_by_type(
                StatusCode::OK,
                &ep.response_format,
                &serde_json::json!({ "deleted": true, "id": rid }),
            ))
        }
        _ => Err(AppError::MethodNotAllowed("Unsupported stateful method".to_string())),
    }
}

fn apply_custom_headers(res: &mut Response, headers_json: &serde_json::Value) {
    if let Some(map) = headers_json.as_object() {
        for (k, v) in map {
            if let Some(val_str) = v.as_str()
                && let (Ok(hn), Ok(hv)) = (
                    HeaderName::from_bytes(k.as_bytes()),
                    HeaderValue::from_str(val_str),
                )
            {
                res.headers_mut().insert(hn, hv);
            }
        }
    }
}
