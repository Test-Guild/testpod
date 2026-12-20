use std::time::Instant;

use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use dashmap::DashMap;

use crate::security::crypto::constant_time_eq_str;
use crate::state::AppState;

struct Bucket {
    tokens: f64,
    last_refill: Instant,
}

pub struct RateLimiter {
    rate_per_sec: f64,
    burst: f64,
    buckets: DashMap<String, Bucket>,
}

impl RateLimiter {
    pub fn new(rate_per_sec: u64, burst: u64) -> Self {
        Self {
            rate_per_sec: rate_per_sec.max(1) as f64,
            burst: burst.max(1) as f64,
            buckets: DashMap::new(),
        }
    }

    pub fn check(&self, key: &str) -> (bool, u64) {
        let now = Instant::now();
        let mut entry = self.buckets.entry(key.to_string()).or_insert_with(|| Bucket {
            tokens: self.burst,
            last_refill: now,
        });

        let elapsed = now.duration_since(entry.last_refill).as_secs_f64();
        entry.tokens = (entry.tokens + elapsed * self.rate_per_sec).min(self.burst);
        entry.last_refill = now;

        if entry.tokens >= 1.0 {
            entry.tokens -= 1.0;
            (true, entry.tokens.floor() as u64)
        } else {
            (false, 0)
        }
    }

    pub fn cleanup_stale(&self, max_idle_secs: u64) {
        let now = Instant::now();
        self.buckets
            .retain(|_, bucket| now.duration_since(bucket.last_refill).as_secs() < max_idle_secs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_rate_limiter_burst_and_cleanup() {
        let rl = RateLimiter::new(1, 2);
        assert!(rl.check("ip-1").0);
        assert!(rl.check("ip-1").0);
        assert!(!rl.check("ip-1").0);
        rl.cleanup_stale(0);
        assert!(rl.buckets.is_empty());
    }
}

pub async fn rate_limit_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let path = req.uri().path();
    if path == "/healthz" || path == "/readyz" || path == "/metrics" {
        return next.run(req).await;
    }

    // Allow load testers with valid X-Load-Test-Bypass token to benchmark without hitting rate limit
    if let Some(bypass) = req
        .headers()
        .get("x-load-test-bypass")
        .and_then(|v| v.to_str().ok())
        && constant_time_eq_str(bypass, &state.config.load_test_bypass_token)
    {
        return next.run(req).await;
    }

    let client_key = req
        .headers()
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.split(',').next())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "local-client".to_string());

    let (allowed, remaining) = state.rate_limiter.check(&client_key);
    if !allowed {
        let mut res = (
            StatusCode::TOO_MANY_REQUESTS,
            axum::Json(serde_json::json!({
                "error": "rate_limit_exceeded",
                "message": "Too many requests. Pass X-Load-Test-Bypass header for unrestricted load tests.",
                "status": 429
            })),
        )
            .into_response();
        res.headers_mut()
            .insert("retry-after", HeaderValue::from_static("1"));
        return res;
    }

    let mut res = next.run(req).await;
    if let Ok(limit_hv) = HeaderValue::from_str(&state.config.rate_limit_burst.to_string()) {
        res.headers_mut().insert("x-ratelimit-limit", limit_hv);
    }
    if let Ok(rem_hv) = HeaderValue::from_str(&remaining.to_string()) {
        res.headers_mut().insert("x-ratelimit-remaining", rem_hv);
    }
    res
}
