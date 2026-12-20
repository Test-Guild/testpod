use axum::Json;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;

use crate::auth::verify_oauth2_token;
use crate::error::AppError;
use crate::security::crypto::{
    constant_time_eq_str, decode_basic_auth, generate_random_token, hash_password, sha256_b64url,
    sha256_hex, verify_password,
};
use crate::state::AppState;

#[derive(Deserialize)]
pub struct AuthorizeQuery {
    pub response_type: String,
    pub client_id: String,
    pub redirect_uri: String,
    #[serde(default = "default_scope")]
    pub scope: String,
    pub state: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
}

fn default_scope() -> String {
    "openid profile email".to_string()
}

#[derive(Deserialize)]
pub struct AuthorizeConsentReq {
    pub client_id: String,
    pub redirect_uri: String,
    pub scope: String,
    pub state: Option<String>,
    pub code_challenge: Option<String>,
    pub code_challenge_method: Option<String>,
    pub username_or_email: String,
    pub password: String,
}

#[derive(Deserialize)]
pub struct TokenReq {
    pub grant_type: String,
    pub code: Option<String>,
    pub redirect_uri: Option<String>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub code_verifier: Option<String>,
    pub refresh_token: Option<String>,
    pub scope: Option<String>,
}

#[derive(Deserialize)]
pub struct IntrospectOrRevokeReq {
    pub token: String,
}

#[derive(Deserialize)]
pub struct CreateOAuthClientReq {
    pub name: String,
    pub redirect_uris: Vec<String>,
    #[serde(default = "default_grants")]
    pub grant_types: Vec<String>,
    #[serde(default = "default_scopes_vec")]
    pub scopes: Vec<String>,
    #[serde(default)]
    pub is_public: bool,
}

fn default_grants() -> Vec<String> {
    vec![
        "authorization_code".to_string(),
        "client_credentials".to_string(),
        "refresh_token".to_string(),
    ]
}

fn default_scopes_vec() -> Vec<String> {
    vec!["openid".to_string(), "profile".to_string(), "email".to_string(), "api".to_string()]
}

#[derive(Serialize)]
pub struct OAuthTokenRes {
    pub access_token: String,
    pub token_type: String,
    pub expires_in: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
    pub scope: String,
}

pub async fn openid_configuration(headers: HeaderMap) -> Json<serde_json::Value> {
    let host = headers
        .get("host")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("localhost:8443");
    let issuer = format!("https://{host}");
    Json(serde_json::json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}/oauth/authorize"),
        "token_endpoint": format!("{issuer}/oauth/token"),
        "userinfo_endpoint": format!("{issuer}/oauth/userinfo"),
        "introspection_endpoint": format!("{issuer}/oauth/introspect"),
        "revocation_endpoint": format!("{issuer}/oauth/revoke"),
        "jwks_uri": format!("{issuer}/.well-known/jwks.json"),
        "response_types_supported": ["code"],
        "grant_types_supported": ["authorization_code", "client_credentials", "refresh_token"],
        "code_challenge_methods_supported": ["S256", "plain"],
        "token_endpoint_auth_methods_supported": ["client_secret_basic", "client_secret_post", "none"],
        "scopes_supported": ["openid", "profile", "email", "api", "read", "write"]
    }))
}

pub async fn jwks_endpoint() -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "keys": [
            {
                "kty": "oct",
                "use": "sig",
                "alg": "HS256",
                "kid": "testpod-hs256-1"
            }
        ]
    }))
}

pub async fn authorize_info(
    State(state): State<AppState>,
    Query(q): Query<AuthorizeQuery>,
) -> Result<Json<serde_json::Value>, AppError> {
    if q.response_type != "code" {
        return Err(AppError::BadRequest(
            "Only response_type=code is supported".to_string(),
        ));
    }
    let client = sqlx::query(
        "SELECT client_id, name, redirect_uris, scopes, is_public FROM oauth_clients WHERE client_id = $1",
    )
    .bind(&q.client_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::BadRequest("Unknown client_id".to_string()))?;

    let redirect_uris: Vec<String> = client.get("redirect_uris");
    if !redirect_uris.iter().any(|u| u == &q.redirect_uri) {
        return Err(AppError::BadRequest("Invalid redirect_uri for client".to_string()));
    }

    Ok(Json(serde_json::json!({
        "client_id": q.client_id,
        "client_name": client.get::<String, _>("name"),
        "redirect_uri": q.redirect_uri,
        "scope": q.scope,
        "state": q.state,
        "pkce_challenge_present": q.code_challenge.is_some(),
        "pkce_method": q.code_challenge_method,
        "is_public": client.get::<bool, _>("is_public"),
        "note": "POST to /oauth/authorize with username_or_email & password to approve and receive authorization code"
    })))
}

pub async fn authorize_approve(
    State(state): State<AppState>,
    Json(req): Json<AuthorizeConsentReq>,
) -> Result<Json<serde_json::Value>, AppError> {
    let client = sqlx::query(
        "SELECT redirect_uris FROM oauth_clients WHERE client_id = $1",
    )
    .bind(&req.client_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::BadRequest("Unknown client_id".to_string()))?;

    let redirect_uris: Vec<String> = client.get("redirect_uris");
    if !redirect_uris.iter().any(|u| u == &req.redirect_uri) {
        return Err(AppError::BadRequest("redirect_uri not registered".to_string()));
    }

    let user = sqlx::query(
        "SELECT id, password_hash, is_active FROM users WHERE email = $1 OR username = $1",
    )
    .bind(req.username_or_email.trim())
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::unauthorized("Invalid user credentials"))?;

    let active: bool = user.get("is_active");
    let pw_hash: String = user.get("password_hash");
    if !active || !verify_password(&req.password, &pw_hash) {
        return Err(AppError::unauthorized("Invalid user credentials"));
    }

    let user_id: Uuid = user.get("id");
    let code = format!("tp_code_{}", generate_random_token(24));
    let expires_at = Utc::now() + Duration::minutes(10);

    sqlx::query(
        r#"
        INSERT INTO oauth_auth_codes
            (code, client_id, user_id, redirect_uri, scope, code_challenge, code_challenge_method, expires_at)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(&code)
    .bind(&req.client_id)
    .bind(user_id)
    .bind(&req.redirect_uri)
    .bind(&req.scope)
    .bind(&req.code_challenge)
    .bind(&req.code_challenge_method)
    .bind(expires_at)
    .execute(&state.db)
    .await?;

    let sep = if req.redirect_uri.contains('?') { '&' } else { '?' };
    let redirect_to = match &req.state {
        Some(st) => format!(
            "{}{}code={}&state={}",
            req.redirect_uri,
            sep,
            urlencoding::encode(&code),
            urlencoding::encode(st)
        ),
        None => format!("{}{}code={}", req.redirect_uri, sep, urlencoding::encode(&code)),
    };

    Ok(Json(serde_json::json!({
        "code": code,
        "state": req.state,
        "redirect_to": redirect_to,
        "expires_in": 600
    })))
}

pub async fn token_endpoint(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Result<Json<OAuthTokenRes>, AppError> {
    let ct = headers
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("application/x-www-form-urlencoded");

    let req: TokenReq = if ct.contains("application/json") {
        serde_json::from_slice(&body)
            .map_err(|e| AppError::BadRequest(format!("Invalid JSON token request: {e}")))?
    } else {
        parse_form_token_req(&body)?
    };

    // Extract client credentials from Basic header or body
    let (hdr_cid, hdr_csec) = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(decode_basic_auth)
        .map(|(u, p)| (Some(u), Some(p)))
        .unwrap_or((None, None));

    let client_id = hdr_cid
        .or(req.client_id.clone())
        .ok_or_else(|| AppError::unauthorized("Missing client_id"))?;
    let client_secret = hdr_csec.or(req.client_secret.clone());

    let client = sqlx::query(
        "SELECT client_secret_hash, grant_types, scopes, is_public FROM oauth_clients WHERE client_id = $1",
    )
    .bind(&client_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::unauthorized("Unknown OAuth2 client"))?;

    let is_public: bool = client.get("is_public");
    let secret_hash: String = client.get("client_secret_hash");
    let grant_types: Vec<String> = client.get("grant_types");
    let allowed_scopes: Vec<String> = client.get("scopes");

    if !grant_types.iter().any(|g| g == &req.grant_type) {
        return Err(AppError::BadRequest(format!(
            "Client not authorized for grant_type={}",
            req.grant_type
        )));
    }

    if !is_public {
        let sec = client_secret
            .as_deref()
            .ok_or_else(|| AppError::unauthorized("Missing client_secret for confidential client"))?;
        if !verify_password(sec, &secret_hash) {
            return Err(AppError::unauthorized("Invalid client_secret"));
        }
    }

    match req.grant_type.as_str() {
        "client_credentials" => {
            let scope = req
                .scope
                .unwrap_or_else(|| allowed_scopes.join(" "));
            issue_oauth_tokens(&state, &client_id, None, &scope, false).await
        }
        "authorization_code" => {
            let code = req
                .code
                .ok_or_else(|| AppError::BadRequest("Missing authorization code".to_string()))?;
            let row = sqlx::query(
                r#"
                SELECT client_id, user_id, redirect_uri, scope, code_challenge, code_challenge_method, expires_at, used
                FROM oauth_auth_codes
                WHERE code = $1
                "#,
            )
            .bind(&code)
            .fetch_optional(&state.db)
            .await?
            .ok_or_else(|| AppError::BadRequest("Invalid authorization code".to_string()))?;

            let used: bool = row.get("used");
            let exp: chrono::DateTime<Utc> = row.get("expires_at");
            let code_cid: String = row.get("client_id");
            let code_redir: String = row.get("redirect_uri");
            if used || exp < Utc::now() || code_cid != client_id {
                return Err(AppError::BadRequest("Authorization code expired, used, or client mismatch".to_string()));
            }
            if let Some(redir) = &req.redirect_uri
                && redir != &code_redir
            {
                return Err(AppError::BadRequest("redirect_uri mismatch".to_string()));
            }

            // Verify PKCE if present
            let challenge: Option<String> = row.get("code_challenge");
            let method: Option<String> = row.get("code_challenge_method");
            if let Some(ch) = challenge {
                let verifier = req
                    .code_verifier
                    .ok_or_else(|| AppError::BadRequest("Missing PKCE code_verifier".to_string()))?;
                let computed = match method.as_deref() {
                    Some("S256") => sha256_b64url(verifier.as_bytes()),
                    _ => verifier,
                };
                if !constant_time_eq_str(&computed, &ch) {
                    return Err(AppError::BadRequest("PKCE code_verifier invalid".to_string()));
                }
            }

            sqlx::query("UPDATE oauth_auth_codes SET used = true WHERE code = $1")
                .bind(&code)
                .execute(&state.db)
                .await?;

            let user_id: Uuid = row.get("user_id");
            let scope: String = row.get("scope");
            issue_oauth_tokens(&state, &client_id, Some(user_id), &scope, true).await
        }
        "refresh_token" => {
            let rt = req
                .refresh_token
                .ok_or_else(|| AppError::BadRequest("Missing refresh_token".to_string()))?;
            let rt_hash = sha256_hex(rt.as_bytes());
            let row = sqlx::query(
                "SELECT client_id, user_id, scope, expires_at, revoked FROM oauth_tokens WHERE token_hash = $1 AND token_type = 'refresh'",
            )
            .bind(&rt_hash)
            .fetch_optional(&state.db)
            .await?
            .ok_or_else(|| AppError::unauthorized("Invalid refresh_token"))?;

            let revoked: bool = row.get("revoked");
            let exp: chrono::DateTime<Utc> = row.get("expires_at");
            let tok_cid: String = row.get("client_id");
            if revoked || exp < Utc::now() || tok_cid != client_id {
                return Err(AppError::unauthorized("Refresh token expired, revoked, or client mismatch"));
            }

            // Rotate refresh token
            sqlx::query("UPDATE oauth_tokens SET revoked = true WHERE token_hash = $1")
                .bind(&rt_hash)
                .execute(&state.db)
                .await?;

            let user_id: Option<Uuid> = row.get("user_id");
            let scope: String = row.get("scope");
            issue_oauth_tokens(&state, &client_id, user_id, &scope, true).await
        }
        other => Err(AppError::BadRequest(format!("Unsupported grant_type: {other}"))),
    }
}

async fn issue_oauth_tokens(
    state: &AppState,
    client_id: &str,
    user_id: Option<Uuid>,
    scope: &str,
    include_refresh: bool,
) -> Result<Json<OAuthTokenRes>, AppError> {
    let access_token = format!("tpo_at_{}", generate_random_token(32));
    let access_hash = sha256_hex(access_token.as_bytes());
    let access_ttl = 3600i64;
    let access_exp = Utc::now() + Duration::seconds(access_ttl);

    sqlx::query(
        r#"
        INSERT INTO oauth_tokens (token_hash, token_type, client_id, user_id, scope, expires_at)
        VALUES ($1, 'access', $2, $3, $4, $5)
        "#,
    )
    .bind(&access_hash)
    .bind(client_id)
    .bind(user_id)
    .bind(scope)
    .bind(access_exp)
    .execute(&state.db)
    .await?;

    let refresh_token = if include_refresh {
        let rt = format!("tpo_rt_{}", generate_random_token(32));
        let rt_hash = sha256_hex(rt.as_bytes());
        let rt_exp = Utc::now() + Duration::days(7);
        sqlx::query(
            r#"
            INSERT INTO oauth_tokens (token_hash, token_type, client_id, user_id, scope, expires_at)
            VALUES ($1, 'refresh', $2, $3, $4, $5)
            "#,
        )
        .bind(&rt_hash)
        .bind(client_id)
        .bind(user_id)
        .bind(scope)
        .bind(rt_exp)
        .execute(&state.db)
        .await?;
        Some(rt)
    } else {
        None
    };

    Ok(Json(OAuthTokenRes {
        access_token,
        token_type: "Bearer".to_string(),
        expires_in: access_ttl,
        refresh_token,
        scope: scope.to_string(),
    }))
}

fn parse_form_token_req(body: &[u8]) -> Result<TokenReq, AppError> {
    let s = std::str::from_utf8(body)
        .map_err(|_| AppError::BadRequest("Invalid UTF-8 form body".to_string()))?;
    let mut map = std::collections::HashMap::new();
    for pair in s.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            let dk = urlencoding::decode(k).unwrap_or_default().into_owned();
            let dv = urlencoding::decode(v).unwrap_or_default().into_owned();
            map.insert(dk, dv);
        }
    }
    let grant_type = map
        .remove("grant_type")
        .ok_or_else(|| AppError::BadRequest("Missing grant_type".to_string()))?;
    Ok(TokenReq {
        grant_type,
        code: map.remove("code"),
        redirect_uri: map.remove("redirect_uri"),
        client_id: map.remove("client_id"),
        client_secret: map.remove("client_secret"),
        code_verifier: map.remove("code_verifier"),
        refresh_token: map.remove("refresh_token"),
        scope: map.remove("scope"),
    })
}

pub async fn introspect(
    State(state): State<AppState>,
    Json(req): Json<IntrospectOrRevokeReq>,
) -> Result<Json<serde_json::Value>, AppError> {
    let hash = sha256_hex(req.token.as_bytes());
    let row = sqlx::query(
        "SELECT token_type, client_id, user_id, scope, expires_at, revoked FROM oauth_tokens WHERE token_hash = $1",
    )
    .bind(&hash)
    .fetch_optional(&state.db)
    .await?;

    if let Some(r) = row {
        let revoked: bool = r.get("revoked");
        let exp: chrono::DateTime<Utc> = r.get("expires_at");
        let active = !revoked && exp > Utc::now();
        return Ok(Json(serde_json::json!({
            "active": active,
            "token_type": r.get::<String, _>("token_type"),
            "client_id": r.get::<String, _>("client_id"),
            "sub": r.get::<Option<Uuid>, _>("user_id"),
            "scope": r.get::<String, _>("scope"),
            "exp": exp.timestamp()
        })));
    }

    Ok(Json(serde_json::json!({ "active": false })))
}

pub async fn revoke(
    State(state): State<AppState>,
    Json(req): Json<IntrospectOrRevokeReq>,
) -> Result<impl IntoResponse, AppError> {
    let hash = sha256_hex(req.token.as_bytes());
    sqlx::query("UPDATE oauth_tokens SET revoked = true WHERE token_hash = $1")
        .bind(&hash)
        .execute(&state.db)
        .await?;
    Ok((StatusCode::OK, Json(serde_json::json!({ "revoked": true }))))
}

pub async fn userinfo(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Json<serde_json::Value>, AppError> {
    let ctx = verify_oauth2_token(&state, &headers).await?;
    Ok(Json(serde_json::json!({
        "sub": ctx.subject,
        "preferred_username": ctx.username,
        "role": ctx.role,
        "scopes": ctx.scopes
    })))
}

pub async fn list_oauth_clients(
    State(state): State<AppState>,
) -> Result<Json<Vec<serde_json::Value>>, AppError> {
    let rows = sqlx::query(
        "SELECT id, client_id, name, redirect_uris, grant_types, scopes, is_public, created_at FROM oauth_clients ORDER BY created_at DESC",
    )
    .fetch_all(&state.db)
    .await?;

    let list = rows
        .into_iter()
        .map(|r| {
            serde_json::json!({
                "id": r.get::<Uuid, _>("id"),
                "client_id": r.get::<String, _>("client_id"),
                "name": r.get::<String, _>("name"),
                "redirect_uris": r.get::<Vec<String>, _>("redirect_uris"),
                "grant_types": r.get::<Vec<String>, _>("grant_types"),
                "scopes": r.get::<Vec<String>, _>("scopes"),
                "is_public": r.get::<bool, _>("is_public"),
                "created_at": r.get::<chrono::DateTime<Utc>, _>("created_at")
            })
        })
        .collect();
    Ok(Json(list))
}

pub async fn create_oauth_client(
    State(state): State<AppState>,
    Json(req): Json<CreateOAuthClientReq>,
) -> Result<(StatusCode, Json<serde_json::Value>), AppError> {
    let client_id = format!("client_{}", generate_random_token(10));
    let client_secret = format!("sec_{}", generate_random_token(24));
    let secret_hash = hash_password(&client_secret).map_err(AppError::Internal)?;

    sqlx::query(
        r#"
        INSERT INTO oauth_clients (client_id, client_secret_hash, name, redirect_uris, grant_types, scopes, is_public)
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(&client_id)
    .bind(&secret_hash)
    .bind(&req.name)
    .bind(&req.redirect_uris)
    .bind(&req.grant_types)
    .bind(&req.scopes)
    .bind(req.is_public)
    .execute(&state.db)
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(serde_json::json!({
            "client_id": client_id,
            "client_secret": if req.is_public { serde_json::Value::Null } else { serde_json::Value::String(client_secret) },
            "name": req.name,
            "redirect_uris": req.redirect_uris,
            "grant_types": req.grant_types,
            "scopes": req.scopes,
            "is_public": req.is_public
        })),
    ))
}
