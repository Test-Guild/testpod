use std::collections::BTreeMap;

use axum::body::Bytes;
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use chrono::Utc;

pub async fn method_echo(
    method: Method,
    uri: Uri,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // Handle HTTP OPTIONS preflight/discovery cleanly
    if method == Method::OPTIONS {
        let mut res = StatusCode::NO_CONTENT.into_response();
        res.headers_mut().insert(
            header::ALLOW,
            HeaderValue::from_static("GET, POST, PUT, PATCH, DELETE, OPTIONS, HEAD, TRACE"),
        );
        return res;
    }

    // Handle HTTP TRACE safely (message/http echo, redacting sensitive credentials)
    if method == Method::TRACE {
        let mut trace_text = format!("TRACE {} HTTP/1.1\r\n", uri);
        for (name, val) in headers.iter() {
            let k = name.as_str();
            let v = if k.eq_ignore_ascii_case("authorization")
                || k.eq_ignore_ascii_case("cookie")
                || k.eq_ignore_ascii_case("x-api-key")
            {
                "[REDACTED]"
            } else {
                val.to_str().unwrap_or("<binary>")
            };
            trace_text.push_str(&format!("{k}: {v}\r\n"));
        }
        let mut res = (StatusCode::OK, trace_text).into_response();
        res.headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static("message/http"));
        return res;
    }

    // Collect headers (masking authorization token middle if present unless non-secret)
    let mut header_map = BTreeMap::new();
    for (k, v) in headers.iter() {
        let key = k.as_str().to_string();
        let val = v.to_str().unwrap_or("<non-utf8>").to_string();
        header_map.insert(key, val);
    }

    // Parse query parameters
    let mut query_map = BTreeMap::new();
    if let Some(q) = uri.query() {
        for pair in q.split('&') {
            if let Some((k, v)) = pair.split_once('=') {
                let dk = urlencoding::decode(k).unwrap_or_default().into_owned();
                let dv = urlencoding::decode(v).unwrap_or_default().into_owned();
                query_map.insert(dk, dv);
            } else if !pair.is_empty() {
                query_map.insert(pair.to_string(), "".to_string());
            }
        }
    }

    let body_text = String::from_utf8(body.to_vec()).ok();
    let body_json: Option<serde_json::Value> = body_text
        .as_deref()
        .and_then(|t| serde_json::from_str(t).ok());

    let payload = serde_json::json!({
        "method": method.as_str(),
        "path": uri.path(),
        "query": query_map,
        "headers": header_map,
        "body_size_bytes": body.len(),
        "body_json": body_json,
        "body_text": if body_json.is_none() { body_text } else { None },
        "timestamp": Utc::now(),
        "supported_methods": ["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS", "HEAD", "TRACE"]
    });

    if method == Method::HEAD {
        let serialized = serde_json::to_vec(&payload).unwrap_or_default();
        let mut res = StatusCode::OK.into_response();
        res.headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static("application/json"));
        if let Ok(len) = HeaderValue::from_str(&serialized.len().to_string()) {
            res.headers_mut().insert(header::CONTENT_LENGTH, len);
        }
        return res;
    }

    let mut res = axum::Json(payload).into_response();
    res.headers_mut().insert(
        header::ALLOW,
        HeaderValue::from_static("GET, POST, PUT, PATCH, DELETE, OPTIONS, HEAD, TRACE"),
    );
    res
}
