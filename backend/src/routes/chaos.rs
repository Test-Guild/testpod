use std::convert::Infallible;
use std::sync::atomic::Ordering;
use std::time::Duration;

use axum::Json;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use futures::stream::Stream;
use rand::Rng;
use serde::Deserialize;

use crate::state::AppState;

#[derive(Deserialize)]
pub struct FlakyQuery {
    #[serde(default = "default_fail_rate")]
    pub fail_rate: f64,
    #[serde(default = "default_fail_status")]
    pub fail_status: u16,
}

fn default_fail_rate() -> f64 {
    0.35
}
fn default_fail_status() -> u16 {
    503
}

pub async fn status_code(Path(code): Path<u16>) -> Response {
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::BAD_REQUEST);
    if status == StatusCode::NO_CONTENT || status == StatusCode::NOT_MODIFIED {
        return status.into_response();
    }
    if matches!(
        status,
        StatusCode::MOVED_PERMANENTLY
            | StatusCode::FOUND
            | StatusCode::TEMPORARY_REDIRECT
            | StatusCode::PERMANENT_REDIRECT
    ) {
        let mut res = (
            status,
            Json(serde_json::json!({
                "status": status.as_u16(),
                "redirect_to": "/lab/navigation?redirected=true"
            })),
        )
            .into_response();
        res.headers_mut().insert(
            header::LOCATION,
            HeaderValue::from_static("/lab/navigation?redirected=true"),
        );
        return res;
    }

    (
        status,
        Json(serde_json::json!({
            "status": status.as_u16(),
            "reason": status.canonical_reason().unwrap_or("Custom"),
            "timestamp": Utc::now()
        })),
    )
        .into_response()
}

pub async fn delay(Path(ms): Path<u64>) -> Json<serde_json::Value> {
    let bounded = ms.min(30_000);
    tokio::time::sleep(Duration::from_millis(bounded)).await;
    Json(serde_json::json!({
        "delayed_ms": bounded,
        "timestamp": Utc::now()
    }))
}

pub async fn flaky(Query(q): Query<FlakyQuery>) -> Response {
    let rate = q.fail_rate.clamp(0.0, 1.0);
    let roll: f64 = rand::thread_rng().r#gen();
    if roll < rate {
        let st = StatusCode::from_u16(q.fail_status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE);
        return (
            st,
            Json(serde_json::json!({
                "flaky_outcome": "failed",
                "roll": roll,
                "fail_rate": rate,
                "status": st.as_u16()
            })),
        )
            .into_response();
    }

    Json(serde_json::json!({
        "flaky_outcome": "succeeded",
        "roll": roll,
        "fail_rate": rate,
        "status": 200
    }))
    .into_response()
}

pub async fn large_payload(Path(kb): Path<usize>) -> Response {
    let capped_kb = kb.clamp(1, 10_240);
    let target_bytes = capped_kb * 1024;
    let chunk = "0123456789abcdeftestpodloadpayload";
    let mut payload = String::with_capacity(target_bytes);
    while payload.len() < target_bytes {
        payload.push_str(chunk);
    }
    payload.truncate(target_bytes);

    let mut res = (
        StatusCode::OK,
        Json(serde_json::json!({
            "requested_kb": capped_kb,
            "actual_bytes": payload.len(),
            "data": payload
        })),
    )
        .into_response();
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

pub async fn sse_stream() -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let stream = tokio_stream::wrappers::IntervalStream::new(tokio::time::interval(
        Duration::from_secs(1),
    ));
    let mut seq = 0u64;
    let mapped = futures::StreamExt::map(stream, move |_| {
        seq += 1;
        let data = serde_json::json!({
            "sequence": seq,
            "timestamp": Utc::now(),
            "message": format!("SSE heartbeat #{seq}")
        })
        .to_string();
        Ok(Event::default().event("tick").id(seq.to_string()).data(data))
    });
    Sse::new(mapped).keep_alive(KeepAlive::default())
}

pub async fn ws_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

async fn handle_ws(mut socket: WebSocket, state: AppState) {
    state
        .metrics
        .active_ws_connections
        .fetch_add(1, Ordering::Relaxed);
    let mut rx = state.ws_tx.subscribe();

    let _ = socket
        .send(Message::Text(
            serde_json::json!({
                "type": "welcome",
                "message": "Connected to TestPod WebSocket Echo & Broadcast Lab",
                "timestamp": Utc::now()
            })
            .to_string()
            .into(),
        ))
        .await;

    loop {
        tokio::select! {
            msg = socket.recv() => {
                match msg {
                    Some(Ok(Message::Text(text))) => {
                        let echo = serde_json::json!({
                            "type": "echo",
                            "payload": text.to_string(),
                            "timestamp": Utc::now()
                        }).to_string();
                        if socket.send(Message::Text(echo.clone().into())).await.is_err() {
                            break;
                        }
                        let _ = state.ws_tx.send(echo);
                    }
                    Some(Ok(Message::Binary(bin))) => {
                        if socket.send(Message::Binary(bin)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Ping(p))) => {
                        if socket.send(Message::Pong(p)).await.is_err() {
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | None => break,
                    _ => {}
                }
            }
            Ok(broadcast_msg) = rx.recv() => {
                // Keep connection alive with broadcasts if needed
                let _ = broadcast_msg;
            }
        }
    }

    state
        .metrics
        .active_ws_connections
        .fetch_sub(1, Ordering::Relaxed);
}
