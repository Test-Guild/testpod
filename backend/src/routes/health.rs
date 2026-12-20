use std::sync::atomic::Ordering;

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};

use crate::state::AppState;

pub async fn healthz() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "status": "ok",
        "service": "testpod-api"
    }))
}

pub async fn readyz(State(state): State<AppState>) -> Response {
    match sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await
    {
        Ok(_) => Json(serde_json::json!({
            "status": "ready",
            "postgres": "connected"
        }))
        .into_response(),
        Err(e) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(serde_json::json!({
                "status": "not_ready",
                "postgres": format!("error: {e}")
            })),
        )
            .into_response(),
    }
}

pub async fn prometheus_metrics(State(state): State<AppState>) -> Response {
    let total = state.metrics.total_requests.load(Ordering::Relaxed);
    let errors = state.metrics.total_errors.load(Ordering::Relaxed);
    let auth_fail = state.metrics.auth_failures.load(Ordering::Relaxed);
    let ws = state.metrics.active_ws_connections.load(Ordering::Relaxed);
    let mocks = state.metrics.dynamic_mock_hits.load(Ordering::Relaxed);

    let mut out = format!(
        "# HELP testpod_requests_total Total HTTP requests handled\n\
         # TYPE testpod_requests_total counter\n\
         testpod_requests_total {total}\n\
         # HELP testpod_errors_total Total 4xx/5xx responses\n\
         # TYPE testpod_errors_total counter\n\
         testpod_errors_total {errors}\n\
         # HELP testpod_auth_failures_total Total 401/403 responses\n\
         # TYPE testpod_auth_failures_total counter\n\
         testpod_auth_failures_total {auth_fail}\n\
         # HELP testpod_active_websocket_connections Current active WebSockets\n\
         # TYPE testpod_active_websocket_connections gauge\n\
         testpod_active_websocket_connections {ws}\n\
         # HELP testpod_dynamic_mock_hits_total Dynamic mock endpoint hits\n\
         # TYPE testpod_dynamic_mock_hits_total counter\n\
         testpod_dynamic_mock_hits_total {mocks}\n"
    );

    for entry in state.metrics.by_method.iter() {
        out.push_str(&format!(
            "testpod_requests_by_method_total{{method=\"{}\"}} {}\n",
            entry.key(),
            entry.value()
        ));
    }

    let mut res = out.into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    res
}
