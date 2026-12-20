use std::time::Instant;

use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;

use crate::state::AppState;

pub async fn audit_logging_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let start = Instant::now();
    let method = req.method().to_string();
    let path = req.uri().path().to_string();
    let query_string = req.uri().query().unwrap_or("").to_string();

    let namespace = req
        .headers()
        .get("x-test-namespace")
        .or_else(|| req.headers().get("x-test-run-id"))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "default".to_string());

    let request_id = req
        .headers()
        .get("x-request-id")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string())
        .unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

    let content_type = req
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let auth_scheme = detect_auth_scheme(req.headers());
    let remote_ip = req
        .headers()
        .get("x-forwarded-for")
        .or_else(|| req.headers().get("x-real-ip"))
        .and_then(|v| v.to_str().ok())
        .map(|s| s.to_string());

    let mut res = next.run(req).await;
    let duration_ms = start.elapsed().as_secs_f64() * 1000.0;
    let status_code = res.status().as_u16();

    state.metrics.record(&method, status_code);

    if let Ok(hv) = axum::http::HeaderValue::from_str(&request_id) {
        res.headers_mut().insert("x-request-id", hv);
    }
    if let Ok(hv) = axum::http::HeaderValue::from_str(&format!("{duration_ms:.2}ms")) {
        res.headers_mut().insert("x-response-time", hv);
    }

    // Skip logging internal analytics polling & healthz to avoid noise
    if path != "/healthz"
        && path != "/readyz"
        && path != "/metrics"
        && !path.starts_with("/api/v1/analytics")
    {
        let db = state.db.clone();
        tokio::spawn(async move {
            let _ = sqlx::query(
                r#"
                INSERT INTO request_audit_logs
                    (namespace, request_id, method, path, query_string, auth_scheme, content_type, status_code, duration_ms, remote_ip)
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                "#,
            )
            .bind(namespace)
            .bind(request_id)
            .bind(method)
            .bind(path)
            .bind(query_string)
            .bind(auth_scheme)
            .bind(content_type)
            .bind(status_code as i32)
            .bind(duration_ms)
            .bind(remote_ip)
            .execute(&db)
            .await;
        });
    }

    res
}

fn detect_auth_scheme(headers: &axum::http::HeaderMap) -> String {
    if let Some(auth) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        if auth.starts_with("Basic ") {
            return "basic".to_string();
        }
        if auth.starts_with("Bearer ") {
            return "bearer".to_string();
        }
        if auth.starts_with("Digest ") {
            return "digest".to_string();
        }
        return "custom_authorization".to_string();
    }
    if headers.contains_key("x-api-key") {
        return "api_key".to_string();
    }
    if headers.contains_key("x-signature-256") {
        return "hmac".to_string();
    }
    if headers
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|c| c.contains("testpod_session="))
    {
        return "cookie".to_string();
    }
    if headers.contains_key("x-ssl-client-cert") || headers.contains_key("x-client-cert-cn") {
        return "mtls".to_string();
    }
    "none".to_string()
}
