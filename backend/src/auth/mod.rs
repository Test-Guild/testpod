pub mod handlers;
pub mod oauth;

use axum::http::{HeaderMap, Method};
use chrono::Utc;
use jsonwebtoken::{DecodingKey, Validation, decode};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::error::AppError;
use crate::security::crypto::{
    constant_time_eq_str, decode_basic_auth, hmac_sha256_hex, md5_hex, sha256_hex, verify_password,
};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JwtClaims {
    pub sub: String,
    pub email: String,
    pub username: String,
    pub role: String,
    pub jti: String,
    pub token_type: String,
    pub iat: i64,
    pub exp: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct AuthContext {
    pub scheme: String,
    pub subject: String,
    pub username: Option<String>,
    pub role: String,
    pub scopes: Vec<String>,
}

pub async fn authenticate_request(
    state: &AppState,
    required_scheme: &str,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    query_str: &str,
    body_bytes: &[u8],
) -> Result<AuthContext, AppError> {
    match required_scheme {
        "none" => Ok(AuthContext {
            scheme: "none".to_string(),
            subject: "anonymous".to_string(),
            username: None,
            role: "anonymous".to_string(),
            scopes: vec![],
        }),
        "basic" => verify_basic(state, headers).await,
        "api_key" => verify_api_key(state, headers, query_str).await,
        "bearer" => verify_bearer_jwt(state, headers).await,
        "oauth2" => verify_oauth2_token(state, headers).await,
        "digest" => verify_digest(state, method, path_and_query, headers).await,
        "hmac" => verify_hmac(state, method, path_and_query, headers, body_bytes).await,
        "cookie" => verify_session_cookie(state, headers).await,
        "mtls" => verify_mtls_headers(headers),
        "any" => {
            // Try all schemes in order
            if headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|s| s.starts_with("Bearer "))
            {
                if let Ok(ctx) = verify_bearer_jwt(state, headers).await {
                    return Ok(ctx);
                }
                return verify_oauth2_token(state, headers).await;
            }
            if headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|s| s.starts_with("Basic "))
            {
                return verify_basic(state, headers).await;
            }
            if headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|s| s.starts_with("Digest "))
            {
                return verify_digest(state, method, path_and_query, headers).await;
            }
            if headers.contains_key("x-api-key") || query_str.contains("api_key=") {
                return verify_api_key(state, headers, query_str).await;
            }
            if headers.contains_key("x-signature-256") {
                return verify_hmac(state, method, path_and_query, headers, body_bytes).await;
            }
            if headers
                .get("cookie")
                .and_then(|v| v.to_str().ok())
                .is_some_and(|c| c.contains("testpod_session="))
            {
                return verify_session_cookie(state, headers).await;
            }
            Err(AppError::unauthorized(
                "Missing valid authentication credentials (Bearer, Basic, Digest, API Key, HMAC, or Session Cookie)",
            ))
        }
        other => Err(AppError::BadRequest(format!(
            "Unsupported auth scheme configured: {other}"
        ))),
    }
}

pub async fn verify_basic(state: &AppState, headers: &HeaderMap) -> Result<AuthContext, AppError> {
    let challenge = r#"Basic realm="TestPod Lab", charset="UTF-8""#;
    let auth_header = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| {
            AppError::unauthorized_with_challenge("Missing Authorization: Basic header", challenge)
        })?;

    let (username, password) = decode_basic_auth(auth_header).ok_or_else(|| {
        AppError::unauthorized_with_challenge("Invalid Basic authorization encoding", challenge)
    })?;

    // Check configured static basic auth account first
    if constant_time_eq_str(&username, &state.config.basic_auth_user)
        && constant_time_eq_str(&password, &state.config.basic_auth_pass)
    {
        return Ok(AuthContext {
            scheme: "basic".to_string(),
            subject: username.clone(),
            username: Some(username),
            role: "tester".to_string(),
            scopes: vec!["read".to_string(), "write".to_string()],
        });
    }

    // Fallback: verify against Postgres users table (username or email)
    let row = sqlx::query(
        "SELECT id, username, password_hash, role, is_active FROM users WHERE username = $1 OR email = $1",
    )
    .bind(&username)
    .fetch_optional(&state.db)
    .await?;

    if let Some(row) = row {
        let active: bool = row.get("is_active");
        let hash: String = row.get("password_hash");
        if active && verify_password(&password, &hash) {
            let id: Uuid = row.get("id");
            let uname: String = row.get("username");
            let role: String = row.get("role");
            return Ok(AuthContext {
                scheme: "basic".to_string(),
                subject: id.to_string(),
                username: Some(uname),
                role,
                scopes: vec!["read".to_string(), "write".to_string()],
            });
        }
    }

    Err(AppError::unauthorized_with_challenge(
        "Invalid Basic username or password",
        challenge,
    ))
}

pub async fn verify_api_key(
    state: &AppState,
    headers: &HeaderMap,
    query_str: &str,
) -> Result<AuthContext, AppError> {
    let raw_key = headers
        .get("x-api-key")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.trim().to_string())
        .or_else(|| {
            headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.strip_prefix("ApiKey "))
                .map(|s| s.trim().to_string())
        })
        .or_else(|| {
            query_str.split('&').find_map(|pair| {
                let (k, v) = pair.split_once('=')?;
                if k == "api_key" {
                    Some(urlencoding::decode(v).ok()?.into_owned())
                } else {
                    None
                }
            })
        })
        .ok_or_else(|| {
            AppError::unauthorized(
                "Missing API key (provide X-API-Key header, Authorization: ApiKey <key>, or ?api_key=)",
            )
        })?;

    let key_hash = sha256_hex(raw_key.as_bytes());
    let row = sqlx::query(
        r#"
        SELECT ak.id, ak.user_id, ak.scopes, ak.expires_at, ak.revoked, u.username, u.role, u.is_active
        FROM api_keys ak
        JOIN users u ON u.id = ak.user_id
        WHERE ak.key_hash = $1
        "#,
    )
    .bind(&key_hash)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::unauthorized("Invalid API key"))?;

    let revoked: bool = row.get("revoked");
    let active: bool = row.get("is_active");
    let expires_at: Option<chrono::DateTime<Utc>> = row.get("expires_at");

    if revoked || !active {
        return Err(AppError::unauthorized("API key is revoked or user inactive"));
    }
    if let Some(exp) = expires_at
        && exp < Utc::now()
    {
        return Err(AppError::unauthorized("API key has expired"));
    }

    let key_id: Uuid = row.get("id");
    let user_id: Uuid = row.get("user_id");
    let username: String = row.get("username");
    let role: String = row.get("role");
    let scopes: Vec<String> = row.get("scopes");

    // Update last_used_at asynchronously
    let db = state.db.clone();
    tokio::spawn(async move {
        let _ = sqlx::query("UPDATE api_keys SET last_used_at = now() WHERE id = $1")
            .bind(key_id)
            .execute(&db)
            .await;
    });

    Ok(AuthContext {
        scheme: "api_key".to_string(),
        subject: user_id.to_string(),
        username: Some(username),
        role,
        scopes,
    })
}

pub async fn verify_bearer_jwt(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AuthContext, AppError> {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(|s| s.trim())
        .ok_or_else(|| {
            AppError::unauthorized_with_challenge(
                "Missing Authorization: Bearer <token>",
                r#"Bearer realm="TestPod Lab""#,
            )
        })?;

    let mut validation = Validation::default();
    validation.validate_exp = true;

    let decoded = decode::<JwtClaims>(
        token,
        &DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
        &validation,
    )
    .map_err(|e| {
        AppError::unauthorized_with_challenge(
            format!("Invalid or expired JWT: {e}"),
            r#"Bearer realm="TestPod Lab", error="invalid_token""#,
        )
    })?;

    if decoded.claims.token_type != "access" {
        return Err(AppError::unauthorized("Refresh tokens cannot be used as access tokens"));
    }

    // Check revocation table
    let revoked = sqlx::query("SELECT 1 FROM revoked_jwts WHERE jti = $1")
        .bind(&decoded.claims.jti)
        .fetch_optional(&state.db)
        .await?;

    if revoked.is_some() {
        return Err(AppError::unauthorized_with_challenge(
            "Token has been revoked",
            r#"Bearer realm="TestPod Lab", error="invalid_token""#,
        ));
    }

    Ok(AuthContext {
        scheme: "bearer".to_string(),
        subject: decoded.claims.sub,
        username: Some(decoded.claims.username),
        role: decoded.claims.role,
        scopes: vec!["openid".to_string(), "profile".to_string(), "api".to_string()],
    })
}

pub async fn verify_oauth2_token(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AuthContext, AppError> {
    let token = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(|s| s.trim())
        .ok_or_else(|| {
            AppError::unauthorized_with_challenge(
                "Missing OAuth2 Bearer access token",
                r#"Bearer realm="TestPod OAuth2""#,
            )
        })?;

    let token_hash = sha256_hex(token.as_bytes());
    let row = sqlx::query(
        r#"
        SELECT ot.client_id, ot.user_id, ot.scope, ot.expires_at, ot.revoked, u.username, u.role
        FROM oauth_tokens ot
        LEFT JOIN users u ON u.id = ot.user_id
        WHERE ot.token_hash = $1 AND ot.token_type = 'access'
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(&state.db)
    .await?;

    if let Some(row) = row {
        let revoked: bool = row.get("revoked");
        let expires_at: chrono::DateTime<Utc> = row.get("expires_at");
        if revoked || expires_at < Utc::now() {
            return Err(AppError::unauthorized_with_challenge(
                "OAuth2 token is revoked or expired",
                r#"Bearer realm="TestPod OAuth2", error="invalid_token""#,
            ));
        }
        let client_id: String = row.get("client_id");
        let user_id: Option<Uuid> = row.get("user_id");
        let scope: String = row.get("scope");
        let username: Option<String> = row.try_get("username").ok();
        let role: String = row.try_get("role").unwrap_or_else(|_| "oauth_client".to_string());

        return Ok(AuthContext {
            scheme: "oauth2".to_string(),
            subject: user_id.map(|u| u.to_string()).unwrap_or(client_id),
            username,
            role,
            scopes: scope.split_whitespace().map(|s| s.to_string()).collect(),
        });
    }

    // Fallback: also allow JWT access tokens issued by /auth/login
    verify_bearer_jwt(state, headers).await
}

pub fn make_digest_challenge(state: &AppState) -> String {
    let nonce = crate::security::crypto::generate_random_token(16);
    let opaque = sha256_hex(b"testpod-digest-opaque")[..16].to_string();
    state
        .digest_nonces
        .insert(nonce.clone(), Utc::now().timestamp() + 300);
    format!(
        r#"Digest realm="TestPod Lab", qop="auth", nonce="{nonce}", opaque="{opaque}", algorithm=MD5"#
    )
}

pub async fn verify_digest(
    state: &AppState,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
) -> Result<AuthContext, AppError> {
    let Some(auth_val) = headers.get("authorization").and_then(|v| v.to_str().ok()) else {
        let challenge = make_digest_challenge(state);
        return Err(AppError::unauthorized_with_challenge(
            "HTTP Digest authentication required",
            challenge,
        ));
    };

    let Some(digest_params) = auth_val.strip_prefix("Digest ") else {
        let challenge = make_digest_challenge(state);
        return Err(AppError::unauthorized_with_challenge(
            "Invalid Digest header scheme",
            challenge,
        ));
    };

    let params = parse_digest_params(digest_params);
    let username = params
        .get("username")
        .ok_or_else(|| AppError::unauthorized("Digest missing username"))?;
    let nonce = params
        .get("nonce")
        .ok_or_else(|| AppError::unauthorized("Digest missing nonce"))?;
    let uri = params
        .get("uri")
        .ok_or_else(|| AppError::unauthorized("Digest missing uri"))?;
    let response = params
        .get("response")
        .ok_or_else(|| AppError::unauthorized("Digest missing response"))?;

    // Validate nonce
    let valid_nonce = state
        .digest_nonces
        .get(nonce)
        .is_some_and(|exp| *exp >= Utc::now().timestamp());
    if !valid_nonce {
        let challenge = make_digest_challenge(state);
        return Err(AppError::unauthorized_with_challenge(
            "Digest nonce expired or unknown",
            challenge,
        ));
    }

    // Lookup HA1
    let ha1 = if username == &state.config.basic_auth_user {
        md5_hex(&format!(
            "{}:TestPod Lab:{}",
            state.config.basic_auth_user, state.config.basic_auth_pass
        ))
    } else {
        let row = sqlx::query("SELECT digest_ha1 FROM users WHERE username = $1 AND is_active = true")
            .bind(username)
            .fetch_optional(&state.db)
            .await?
            .ok_or_else(|| AppError::unauthorized("Unknown Digest user"))?;
        row.get::<String, _>("digest_ha1")
    };

    let ha2 = md5_hex(&format!("{}:{}", method.as_str(), uri));
    let expected = if let (Some(qop), Some(nc), Some(cnonce)) =
        (params.get("qop"), params.get("nc"), params.get("cnonce"))
    {
        md5_hex(&format!("{ha1}:{nonce}:{nc}:{cnonce}:{qop}:{ha2}"))
    } else {
        md5_hex(&format!("{ha1}:{nonce}:{ha2}"))
    };

    if !constant_time_eq_str(&expected, response) {
        let challenge = make_digest_challenge(state);
        return Err(AppError::unauthorized_with_challenge(
            "Digest response mismatch",
            challenge,
        ));
    }

    let _ = path_and_query;
    Ok(AuthContext {
        scheme: "digest".to_string(),
        subject: username.clone(),
        username: Some(username.clone()),
        role: "tester".to_string(),
        scopes: vec!["read".to_string()],
    })
}

fn parse_digest_params(input: &str) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    for part in input.split(',') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            let clean_val = v.trim().trim_matches('"').to_string();
            map.insert(k.trim().to_string(), clean_val);
        }
    }
    map
}

pub async fn verify_hmac(
    state: &AppState,
    method: &Method,
    path_and_query: &str,
    headers: &HeaderMap,
    body_bytes: &[u8],
) -> Result<AuthContext, AppError> {
    let sig_header = headers
        .get("x-signature-256")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::unauthorized("Missing X-Signature-256 header"))?;

    let provided_sig = sig_header.strip_prefix("sha256=").unwrap_or(sig_header).trim();

    let ts_header = headers
        .get("x-timestamp")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::unauthorized("Missing X-Timestamp header (unix seconds)"))?;

    let ts: i64 = ts_header
        .parse()
        .map_err(|_| AppError::unauthorized("Invalid X-Timestamp header"))?;
    let now = Utc::now().timestamp();
    if (now - ts).abs() > 300 {
        return Err(AppError::unauthorized(
            "X-Timestamp outside 5-minute replay window",
        ));
    }

    // Canonical message: "{timestamp}.{METHOD}.{path_and_query}.{body}"
    let mut canonical = format!("{}.{}.{}.", ts, method.as_str(), path_and_query).into_bytes();
    canonical.extend_from_slice(body_bytes);

    let expected_canonical = hmac_sha256_hex(&state.config.hmac_default_secret, &canonical);
    let expected_body_only = hmac_sha256_hex(&state.config.hmac_default_secret, body_bytes);

    if constant_time_eq_str(provided_sig, &expected_canonical)
        || constant_time_eq_str(provided_sig, &expected_body_only)
    {
        Ok(AuthContext {
            scheme: "hmac".to_string(),
            subject: "hmac-client".to_string(),
            username: Some("hmac-webhook".to_string()),
            role: "service".to_string(),
            scopes: vec!["webhook".to_string(), "write".to_string()],
        })
    } else {
        Err(AppError::unauthorized("Invalid HMAC-SHA256 signature"))
    }
}

pub async fn verify_session_cookie(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<AuthContext, AppError> {
    let cookie_header = headers
        .get("cookie")
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::unauthorized("Missing Cookie header"))?;

    let session_token = cookie_header
        .split(';')
        .map(|s| s.trim())
        .find_map(|kv| kv.strip_prefix("testpod_session="))
        .ok_or_else(|| AppError::unauthorized("Missing testpod_session cookie"))?;

    let token_hash = sha256_hex(session_token.as_bytes());
    let row = sqlx::query(
        r#"
        SELECT s.user_id, s.expires_at, s.revoked, u.username, u.role, u.is_active
        FROM sessions s
        JOIN users u ON u.id = s.user_id
        WHERE s.session_token_hash = $1
        "#,
    )
    .bind(&token_hash)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::unauthorized("Invalid session cookie"))?;

    let revoked: bool = row.get("revoked");
    let active: bool = row.get("is_active");
    let expires_at: chrono::DateTime<Utc> = row.get("expires_at");
    if revoked || !active || expires_at < Utc::now() {
        return Err(AppError::unauthorized("Session expired or revoked"));
    }

    let user_id: Uuid = row.get("user_id");
    let username: String = row.get("username");
    let role: String = row.get("role");

    Ok(AuthContext {
        scheme: "cookie".to_string(),
        subject: user_id.to_string(),
        username: Some(username),
        role,
        scopes: vec!["session".to_string()],
    })
}

pub fn verify_mtls_headers(headers: &HeaderMap) -> Result<AuthContext, AppError> {
    let verify = headers
        .get("x-ssl-client-verify")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("NONE");
    let cn = headers
        .get("x-client-cert-cn")
        .and_then(|v| v.to_str().ok());

    if verify.eq_ignore_ascii_case("SUCCESS")
        && let Some(subject) = cn
    {
        return Ok(AuthContext {
            scheme: "mtls".to_string(),
            subject: subject.to_string(),
            username: Some(subject.to_string()),
            role: "mtls_client".to_string(),
            scopes: vec!["mtls".to_string()],
        });
    }

    Err(AppError::unauthorized(
        "mTLS verification failed: supply X-SSL-Client-Verify: SUCCESS and X-Client-Cert-CN (or terminate client cert at TLS proxy)",
    ))
}
