use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use chrono::{Duration, Utc};
use jsonwebtoken::{EncodingKey, Header, encode};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::auth::{
    AuthContext, JwtClaims, authenticate_request, verify_basic, verify_bearer_jwt, verify_digest,
    verify_hmac, verify_mtls_headers, verify_session_cookie,
};
use crate::error::AppError;
use crate::security::crypto::{
    generate_random_token, hash_password, hmac_sha256_hex, md5_hex, sha256_hex, verify_password,
};
use crate::state::AppState;

#[derive(Deserialize)]
pub struct RegisterReq {
    pub email: String,
    pub username: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct LoginReq {
    pub identifier: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct RefreshReq {
    pub refresh_token: String,
}

#[derive(Serialize)]
pub struct TokenPairRes {
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: i64,
    pub user: UserSummary,
}

#[derive(Serialize)]
pub struct UserSummary {
    pub id: Uuid,
    pub email: String,
    pub username: String,
    pub role: String,
}

#[derive(Deserialize)]
pub struct CreateApiKeyReq {
    pub name: String,
    #[serde(default = "default_scopes")]
    pub scopes: Vec<String>,
    pub expires_in_days: Option<i64>,
}

fn default_scopes() -> Vec<String> {
    vec!["read".to_string(), "write".to_string()]
}

#[derive(Serialize)]
pub struct CreatedApiKeyRes {
    pub id: Uuid,
    pub name: String,
    pub key_prefix: String,
    pub api_key: String,
    pub scopes: Vec<String>,
    pub expires_at: Option<chrono::DateTime<Utc>>,
}

#[derive(Serialize)]
pub struct ApiKeyItem {
    pub id: Uuid,
    pub name: String,
    pub key_prefix: String,
    pub scopes: Vec<String>,
    pub revoked: bool,
    pub expires_at: Option<chrono::DateTime<Utc>>,
    pub last_used_at: Option<chrono::DateTime<Utc>>,
    pub created_at: chrono::DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct HmacSignReq {
    pub method: String,
    pub path: String,
    #[serde(default)]
    pub body: String,
    pub secret: Option<String>,
}

pub fn issue_jwt_pair(
    state: &AppState,
    user: &UserSummary,
) -> Result<(String, String, i64), AppError> {
    let now = Utc::now();
    let access_ttl = 3600i64;
    let refresh_ttl = 86400 * 7i64;

    let access_claims = JwtClaims {
        sub: user.id.to_string(),
        email: user.email.clone(),
        username: user.username.clone(),
        role: user.role.clone(),
        jti: Uuid::new_v4().to_string(),
        token_type: "access".to_string(),
        iat: now.timestamp(),
        exp: (now + Duration::seconds(access_ttl)).timestamp(),
    };
    let refresh_claims = JwtClaims {
        sub: user.id.to_string(),
        email: user.email.clone(),
        username: user.username.clone(),
        role: user.role.clone(),
        jti: Uuid::new_v4().to_string(),
        token_type: "refresh".to_string(),
        iat: now.timestamp(),
        exp: (now + Duration::seconds(refresh_ttl)).timestamp(),
    };

    let key = EncodingKey::from_secret(state.config.jwt_secret.as_bytes());
    let access = encode(&Header::default(), &access_claims, &key)
        .map_err(|e| AppError::Internal(format!("JWT encode failed: {e}")))?;
    let refresh = encode(&Header::default(), &refresh_claims, &key)
        .map_err(|e| AppError::Internal(format!("JWT encode failed: {e}")))?;

    Ok((access, refresh, access_ttl))
}

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterReq>,
) -> Result<(StatusCode, Json<TokenPairRes>), AppError> {
    if req.password.len() < 8 {
        return Err(AppError::BadRequest(
            "Password must be at least 8 characters".to_string(),
        ));
    }
    let email = req.email.trim().to_lowercase();
    let username = req.username.trim().to_string();
    if email.is_empty() || username.is_empty() {
        return Err(AppError::BadRequest(
            "Email and username are required".to_string(),
        ));
    }

    let pw_hash = hash_password(&req.password).map_err(AppError::Internal)?;
    let digest_ha1 = md5_hex(&format!("{username}:TestPod Lab:{}", req.password));

    let row = sqlx::query(
        r#"
        INSERT INTO users (email, username, password_hash, digest_ha1, role)
        VALUES ($1, $2, $3, $4, 'user')
        RETURNING id, email, username, role
        "#,
    )
    .bind(&email)
    .bind(&username)
    .bind(&pw_hash)
    .bind(&digest_ha1)
    .fetch_one(&state.db)
    .await?;

    let user = UserSummary {
        id: row.get("id"),
        email: row.get("email"),
        username: row.get("username"),
        role: row.get("role"),
    };
    let (access, refresh, ttl) = issue_jwt_pair(&state, &user)?;

    Ok((
        StatusCode::CREATED,
        Json(TokenPairRes {
            access_token: access,
            refresh_token: refresh,
            token_type: "Bearer".to_string(),
            expires_in: ttl,
            user,
        }),
    ))
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginReq>,
) -> Result<Json<TokenPairRes>, AppError> {
    let identifier = req.identifier.trim();
    let row = sqlx::query(
        "SELECT id, email, username, password_hash, role, is_active FROM users WHERE email = $1 OR username = $1",
    )
    .bind(identifier)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::unauthorized("Invalid credentials"))?;

    let active: bool = row.get("is_active");
    let pw_hash: String = row.get("password_hash");
    if !active || !verify_password(&req.password, &pw_hash) {
        return Err(AppError::unauthorized("Invalid credentials"));
    }

    let user = UserSummary {
        id: row.get("id"),
        email: row.get("email"),
        username: row.get("username"),
        role: row.get("role"),
    };
    let (access, refresh, ttl) = issue_jwt_pair(&state, &user)?;

    Ok(Json(TokenPairRes {
        access_token: access,
        refresh_token: refresh,
        token_type: "Bearer".to_string(),
        expires_in: ttl,
        user,
    }))
}

pub async fn refresh_token(
    State(state): State<AppState>,
    Json(req): Json<RefreshReq>,
) -> Result<Json<TokenPairRes>, AppError> {
    let mut validation = jsonwebtoken::Validation::default();
    validation.validate_exp = true;
    let decoded = jsonwebtoken::decode::<JwtClaims>(
        &req.refresh_token,
        &jsonwebtoken::DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
        &validation,
    )
    .map_err(|e| AppError::unauthorized(format!("Invalid refresh token: {e}")))?;

    if decoded.claims.token_type != "refresh" {
        return Err(AppError::unauthorized("Provided token is not a refresh token"));
    }

    let revoked = sqlx::query("SELECT 1 FROM revoked_jwts WHERE jti = $1")
        .bind(&decoded.claims.jti)
        .fetch_optional(&state.db)
        .await?;
    if revoked.is_some() {
        return Err(AppError::unauthorized("Refresh token has been revoked"));
    }

    // Rotate refresh token: revoke old jti
    let exp_dt = chrono::DateTime::from_timestamp(decoded.claims.exp, 0).unwrap_or_else(Utc::now);
    sqlx::query("INSERT INTO revoked_jwts (jti, expires_at) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(&decoded.claims.jti)
        .bind(exp_dt)
        .execute(&state.db)
        .await?;

    let uid = Uuid::parse_str(&decoded.claims.sub)
        .map_err(|_| AppError::unauthorized("Invalid subject UUID"))?;
    let user = UserSummary {
        id: uid,
        email: decoded.claims.email,
        username: decoded.claims.username,
        role: decoded.claims.role,
    };
    let (access, refresh, ttl) = issue_jwt_pair(&state, &user)?;

    Ok(Json(TokenPairRes {
        access_token: access,
        refresh_token: refresh,
        token_type: "Bearer".to_string(),
        expires_in: ttl,
        user,
    }))
}

pub async fn logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    if let Some(token) = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer "))
        .map(|s| s.trim())
    {
        let mut validation = jsonwebtoken::Validation::default();
        validation.validate_exp = false;
        if let Ok(decoded) = jsonwebtoken::decode::<JwtClaims>(
            token,
            &jsonwebtoken::DecodingKey::from_secret(state.config.jwt_secret.as_bytes()),
            &validation,
        ) {
            let exp_dt =
                chrono::DateTime::from_timestamp(decoded.claims.exp, 0).unwrap_or_else(Utc::now);
            let _ = sqlx::query(
                "INSERT INTO revoked_jwts (jti, expires_at) VALUES ($1, $2) ON CONFLICT DO NOTHING",
            )
            .bind(&decoded.claims.jti)
            .bind(exp_dt)
            .execute(&state.db)
            .await;
        }
    }

    Ok(Json(serde_json::json!({
        "logged_out": true,
        "message": "Token revoked"
    })))
}

pub async fn me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AuthContext>, AppError> {
    let ctx = verify_bearer_jwt(&state, &headers).await?;
    Ok(Json(ctx))
}

pub async fn basic_challenge(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let ctx = verify_basic(&state, &headers).await?;
    Ok(Json(serde_json::json!({
        "authenticated": true,
        "auth": ctx,
        "message": "HTTP Basic Authentication succeeded!"
    })))
}

pub async fn digest_challenge(
    State(state): State<AppState>,
    method: Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let pq = uri.path_and_query().map(|x| x.as_str()).unwrap_or("/");
    let ctx = verify_digest(&state, &method, pq, &headers).await?;
    Ok(Json(serde_json::json!({
        "authenticated": true,
        "auth": ctx,
        "message": "HTTP Digest Authentication succeeded!"
    })))
}

pub async fn create_api_key(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<CreateApiKeyReq>,
) -> Result<(StatusCode, Json<CreatedApiKeyRes>), AppError> {
    // Allow authenticated user OR fallback to admin for lab convenience if no header?
    // Better: require Bearer JWT or Basic auth so security best practices are enforced!
    let ctx = if headers.contains_key("authorization") {
        authenticate_request(&state, "any", &Method::POST, "/api/v1/auth/api-keys", &headers, "", &[]).await?
    } else {
        return Err(AppError::unauthorized("Authenticate with Bearer JWT or Basic Auth to create an API key"));
    };

    let user_id = match Uuid::parse_str(&ctx.subject) {
        Ok(id) => id,
        Err(_) => {
            // Lookup admin user when using static basic tester
            let row = sqlx::query("SELECT id FROM users ORDER BY created_at ASC LIMIT 1")
                .fetch_one(&state.db)
                .await?;
            row.get("id")
        }
    };

    let raw_key = format!("tpk_{}", generate_random_token(24));
    let prefix = raw_key[..12].to_string();
    let hash = sha256_hex(raw_key.as_bytes());
    let expires_at = req.expires_in_days.map(|d| Utc::now() + Duration::days(d));

    let row = sqlx::query(
        r#"
        INSERT INTO api_keys (user_id, name, key_prefix, key_hash, scopes, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6)
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(req.name.trim())
    .bind(&prefix)
    .bind(&hash)
    .bind(&req.scopes)
    .bind(expires_at)
    .fetch_one(&state.db)
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(CreatedApiKeyRes {
            id: row.get("id"),
            name: req.name,
            key_prefix: prefix,
            api_key: raw_key,
            scopes: req.scopes,
            expires_at,
        }),
    ))
}

pub async fn list_api_keys(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<Vec<ApiKeyItem>>, AppError> {
    let _ctx = authenticate_request(&state, "any", &Method::GET, "/api/v1/auth/api-keys", &headers, "", &[]).await?;
    let rows = sqlx::query(
        "SELECT id, name, key_prefix, scopes, revoked, expires_at, last_used_at, created_at FROM api_keys ORDER BY created_at DESC LIMIT 100",
    )
    .fetch_all(&state.db)
    .await?;

    let items = rows
        .into_iter()
        .map(|r| ApiKeyItem {
            id: r.get("id"),
            name: r.get("name"),
            key_prefix: r.get("key_prefix"),
            scopes: r.get("scopes"),
            revoked: r.get("revoked"),
            expires_at: r.get("expires_at"),
            last_used_at: r.get("last_used_at"),
            created_at: r.get("created_at"),
        })
        .collect();
    Ok(Json(items))
}

pub async fn revoke_api_key(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<Json<serde_json::Value>, AppError> {
    let _ctx = authenticate_request(&state, "any", &Method::DELETE, "/api/v1/auth/api-keys", &headers, "", &[]).await?;
    let res = sqlx::query("UPDATE api_keys SET revoked = true WHERE id = $1")
        .bind(id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("API key not found".to_string()));
    }
    Ok(Json(serde_json::json!({ "revoked": true, "id": id })))
}

pub async fn session_login(
    State(state): State<AppState>,
    Json(req): Json<LoginReq>,
) -> Result<Response, AppError> {
    let identifier = req.identifier.trim();
    let row = sqlx::query(
        "SELECT id, email, username, password_hash, role, is_active FROM users WHERE email = $1 OR username = $1",
    )
    .bind(identifier)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::unauthorized("Invalid credentials"))?;

    let active: bool = row.get("is_active");
    let pw_hash: String = row.get("password_hash");
    if !active || !verify_password(&req.password, &pw_hash) {
        return Err(AppError::unauthorized("Invalid credentials"));
    }

    let user_id: Uuid = row.get("id");
    let username: String = row.get("username");
    let role: String = row.get("role");

    let raw_session = generate_random_token(32);
    let session_hash = sha256_hex(raw_session.as_bytes());
    let csrf_token = generate_random_token(24);
    let expires_at = Utc::now() + Duration::hours(24);

    sqlx::query(
        "INSERT INTO sessions (session_token_hash, user_id, csrf_token, expires_at) VALUES ($1, $2, $3, $4)",
    )
    .bind(&session_hash)
    .bind(user_id)
    .bind(&csrf_token)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    let mut res = Json(serde_json::json!({
        "authenticated": true,
        "username": username,
        "role": role,
        "csrf_token": csrf_token,
        "expires_at": expires_at
    }))
    .into_response();

    let session_cookie = format!(
        "testpod_session={raw_session}; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=86400"
    );
    let csrf_cookie = format!(
        "testpod_csrf={csrf_token}; Path=/; Secure; SameSite=Lax; Max-Age=86400"
    );
    res.headers_mut()
        .append(header::SET_COOKIE, HeaderValue::from_str(&session_cookie).unwrap());
    res.headers_mut()
        .append(header::SET_COOKIE, HeaderValue::from_str(&csrf_cookie).unwrap());
    Ok(res)
}

pub async fn session_me(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<AuthContext>, AppError> {
    let ctx = verify_session_cookie(&state, &headers).await?;
    Ok(Json(ctx))
}

pub async fn session_logout(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    if let Some(cookie) = headers.get("cookie").and_then(|v| v.to_str().ok())
        && let Some(token) = cookie
            .split(';')
            .map(|s| s.trim())
            .find_map(|kv| kv.strip_prefix("testpod_session="))
    {
        let hash = sha256_hex(token.as_bytes());
        let _ = sqlx::query("UPDATE sessions SET revoked = true WHERE session_token_hash = $1")
            .bind(&hash)
            .execute(&state.db)
            .await;
    }

    let mut res = Json(serde_json::json!({ "logged_out": true })).into_response();
    res.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_static("testpod_session=; Path=/; HttpOnly; Secure; SameSite=Lax; Max-Age=0"),
    );
    res.headers_mut().append(
        header::SET_COOKIE,
        HeaderValue::from_static("testpod_csrf=; Path=/; Secure; SameSite=Lax; Max-Age=0"),
    );
    res
}

pub async fn hmac_sign_helper(
    State(state): State<AppState>,
    Json(req): Json<HmacSignReq>,
) -> Json<serde_json::Value> {
    let ts = Utc::now().timestamp();
    let secret = req
        .secret
        .as_deref()
        .unwrap_or(&state.config.hmac_default_secret);
    let canonical = format!("{}.{}.{}.{}", ts, req.method.to_uppercase(), req.path, req.body);
    let sig_canonical = hmac_sha256_hex(secret, canonical.as_bytes());
    let sig_body_only = hmac_sha256_hex(secret, req.body.as_bytes());

    Json(serde_json::json!({
        "timestamp": ts,
        "x_timestamp": ts.to_string(),
        "x_signature_256": format!("sha256={sig_canonical}"),
        "body_only_signature": format!("sha256={sig_body_only}"),
        "canonical_string": canonical
    }))
}

pub async fn hmac_verify_endpoint(
    State(state): State<AppState>,
    method: Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<serde_json::Value>, AppError> {
    let pq = uri.path_and_query().map(|x| x.as_str()).unwrap_or("/");
    let ctx = verify_hmac(&state, &method, pq, &headers, &body).await?;
    Ok(Json(serde_json::json!({
        "verified": true,
        "auth": ctx
    })))
}

pub async fn mtls_inspect(headers: HeaderMap) -> Json<serde_json::Value> {
    let verify_res = verify_mtls_headers(&headers);
    Json(serde_json::json!({
        "verified": verify_res.is_ok(),
        "auth": verify_res.ok(),
        "headers_seen": {
            "x_ssl_client_verify": headers.get("x-ssl-client-verify").and_then(|v| v.to_str().ok()),
            "x_client_cert_cn": headers.get("x-client-cert-cn").and_then(|v| v.to_str().ok()),
            "x_ssl_client_s_dn": headers.get("x-ssl-client-s-dn").and_then(|v| v.to_str().ok()),
        }
    }))
}

pub async fn protected_probe(
    State(state): State<AppState>,
    Path(scheme): Path<String>,
    method: Method,
    uri: axum::http::Uri,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<serde_json::Value>, AppError> {
    let pq = uri.path_and_query().map(|x| x.as_str()).unwrap_or("/");
    let query = uri.query().unwrap_or("");
    let ctx = authenticate_request(&state, &scheme, &method, pq, &headers, query, &body).await?;

    Ok(Json(serde_json::json!({
        "access": "granted",
        "required_scheme": scheme,
        "auth": ctx,
        "method": method.as_str(),
        "path": uri.path(),
        "timestamp": Utc::now()
    })))
}
