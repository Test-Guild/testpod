#![recursion_limit = "256"]

mod auth;
mod config;
mod error;
mod routes;
mod security;
mod state;

use std::net::SocketAddr;
use std::path::Path;

use axum_server::tls_rustls::RustlsConfig;
use sqlx::postgres::PgPoolOptions;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use crate::config::Config;
use crate::routes::build_router;
use crate::security::crypto::{hash_password, md5_hex, sha256_hex};
use crate::state::AppState;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,testpod_api=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let cfg = Config::from_env();
    tracing::info!(
        api_port = cfg.api_port,
        api_tls_port = cfg.api_tls_port,
        tls_enabled = cfg.tls_enabled,
        "Starting TestPod Rust API server"
    );

    let db = PgPoolOptions::new()
        .max_connections(32)
        .acquire_timeout(std::time::Duration::from_secs(3))
        .connect_lazy(&cfg.database_url)?;

    // Resilient background bootstrap: API starts independently even when Postgres starts later or is stopped
    {
        let boot_db = db.clone();
        let boot_cfg = cfg.clone();
        tokio::spawn(async move {
            loop {
                match sqlx::query_scalar::<_, i32>("SELECT 1")
                    .fetch_one(&boot_db)
                    .await
                {
                    Ok(_) => {
                        match sqlx::migrate!("./migrations").run(&boot_db).await {
                            Ok(_) => {
                                if let Err(e) = seed_defaults(&boot_db, &boot_cfg).await {
                                    tracing::warn!(error = %e, "Default seed skipped/failed");
                                }
                                routes::queues::spawn_visibility_reaper(boot_db.clone());
                                tracing::info!("PostgreSQL connected, migrated, and seeded");
                                break;
                            }
                            Err(e) => {
                                tracing::warn!(error = %e, "Migration failed; retrying in 5s");
                            }
                        }
                    }
                    Err(e) => {
                        tracing::warn!(
                            error = %e,
                            "PostgreSQL not reachable yet — API running in degraded/independent mode; retrying in 5s"
                        );
                    }
                }
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
            }
        });
    }

    let state = AppState::new(db, cfg.clone());

    // Periodic in-memory cleanup for idle rate-limit buckets and expired Digest nonces
    {
        let cleanup_rl = state.rate_limiter.clone();
        let cleanup_nonces = state.digest_nonces.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
            loop {
                interval.tick().await;
                cleanup_rl.cleanup_stale(300);
                let now_ts = chrono::Utc::now().timestamp();
                cleanup_nonces.retain(|_, exp| *exp >= now_ts);
            }
        });
    }

    let app = build_router(state);

    let http_addr = SocketAddr::from(([0, 0, 0, 0], cfg.api_port));
    let http_app = app.clone();
    let http_task = tokio::spawn(async move {
        let listener = tokio::net::TcpListener::bind(http_addr)
            .await
            .expect("Failed to bind HTTP port");
        tracing::info!("HTTP server listening on http://{http_addr}");
        axum::serve(listener, http_app)
            .await
            .expect("HTTP server failed");
    });

    if cfg.tls_enabled
        && Path::new(&cfg.tls_cert_path).exists()
        && Path::new(&cfg.tls_key_path).exists()
    {
        let tls_addr = SocketAddr::from(([0, 0, 0, 0], cfg.api_tls_port));
        let tls_config =
            RustlsConfig::from_pem_file(&cfg.tls_cert_path, &cfg.tls_key_path).await?;
        tracing::info!("HTTPS (Rustls) server listening on https://{tls_addr}");
        axum_server::bind_rustls(tls_addr, tls_config)
            .serve(app.into_make_service())
            .await?;
    } else {
        tracing::warn!("TLS disabled or cert/key not found; serving HTTP only");
        http_task.await?;
    }

    Ok(())
}

async fn seed_defaults(db: &sqlx::PgPool, cfg: &Config) -> Result<(), sqlx::Error> {
    // 1. Admin & default tester users
    let admin_pw = hash_password(&cfg.admin_password).unwrap_or_default();
    let admin_ha1 = md5_hex(&format!("admin:TestPod Lab:{}", cfg.admin_password));
    sqlx::query(
        r#"
        INSERT INTO users (email, username, password_hash, digest_ha1, role)
        VALUES ($1, 'admin', $2, $3, 'admin')
        ON CONFLICT (email) DO NOTHING
        "#,
    )
    .bind(&cfg.admin_email)
    .bind(&admin_pw)
    .bind(&admin_ha1)
    .execute(db)
    .await?;

    let tester_pw = hash_password(&cfg.basic_auth_pass).unwrap_or_default();
    let tester_ha1 = md5_hex(&format!(
        "{}:TestPod Lab:{}",
        cfg.basic_auth_user, cfg.basic_auth_pass
    ));
    let tester_row: Option<(uuid::Uuid,)> = sqlx::query_as(
        r#"
        INSERT INTO users (email, username, password_hash, digest_ha1, role)
        VALUES ('tester@testpod.local', $1, $2, $3, 'tester')
        ON CONFLICT (username) DO UPDATE SET username = EXCLUDED.username
        RETURNING id
        "#,
    )
    .bind(&cfg.basic_auth_user)
    .bind(&tester_pw)
    .bind(&tester_ha1)
    .fetch_optional(db)
    .await?;

    // 2. Demo API Key
    if let Some((tester_id,)) = tester_row {
        let demo_key = "tpk_demo_testpod_key_2026";
        let demo_hash = sha256_hex(demo_key.as_bytes());
        sqlx::query(
            r#"
            INSERT INTO api_keys (user_id, name, key_prefix, key_hash, scopes)
            VALUES ($1, 'Default Practice Key', 'tpk_demo_tes', $2, ARRAY['read','write','admin'])
            ON CONFLICT (key_hash) DO NOTHING
            "#,
        )
        .bind(tester_id)
        .bind(&demo_hash)
        .execute(db)
        .await?;
    }

    // 3. Default OAuth2 Clients
    let pub_secret = hash_password("public-no-secret").unwrap_or_default();
    sqlx::query(
        r#"
        INSERT INTO oauth_clients (client_id, client_secret_hash, name, redirect_uris, grant_types, scopes, is_public)
        VALUES (
            'testpod-public-pkce',
            $1,
            'TestPod Browser PKCE Client',
            ARRAY['https://localhost:8443/lab/auth', 'http://localhost:5173/lab/auth'],
            ARRAY['authorization_code', 'refresh_token'],
            ARRAY['openid', 'profile', 'email', 'api'],
            true
        )
        ON CONFLICT (client_id) DO NOTHING
        "#,
    )
    .bind(&pub_secret)
    .execute(db)
    .await?;

    let conf_secret = hash_password("testpod-oauth-secret").unwrap_or_default();
    sqlx::query(
        r#"
        INSERT INTO oauth_clients (client_id, client_secret_hash, name, redirect_uris, grant_types, scopes, is_public)
        VALUES (
            'testpod-confidential',
            $1,
            'TestPod Confidential API Client',
            ARRAY['https://localhost:8443/lab/auth', 'http://localhost:5173/lab/auth', 'https://localhost:8443/callback'],
            ARRAY['authorization_code', 'client_credentials', 'refresh_token'],
            ARRAY['openid', 'profile', 'email', 'api', 'read', 'write'],
            false
        )
        ON CONFLICT (client_id) DO NOTHING
        "#,
    )
    .bind(&conf_secret)
    .execute(db)
    .await?;

    // 4. Seed sample dynamic endpoints if empty
    let ep_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM dynamic_endpoints")
        .fetch_one(db)
        .await?;
    if ep_count == 0 {
        sqlx::query(
            r#"
            INSERT INTO dynamic_endpoints
                (namespace, slug, name, description, allowed_methods, auth_type, response_format, status_code, stateful_crud)
            VALUES
                ('default', 'orders', 'Stateful Orders API', 'Postgres-backed CRUD mock supporting all HTTP methods', ARRAY['GET','POST','PUT','PATCH','DELETE','OPTIONS','HEAD','TRACE'], 'none', 'json', 200, true),
                ('default', 'secure-xml', 'Bearer XML Echo Endpoint', 'Requires Bearer JWT and responds in XML', ARRAY['POST','GET','OPTIONS'], 'bearer', 'xml', 200, false)
            ON CONFLICT DO NOTHING
            "#,
        )
        .execute(db)
        .await?;
    }

    // 5. Seed sample test items if empty
    let item_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM test_items")
        .fetch_one(db)
        .await?;
    if item_count == 0 {
        let samples = vec![
            ("Playwright E2E Checkout Flow", "e2e", "active", 1, 149.99, vec!["ui", "playwright"]),
            ("k6 500-VU Spike Scenario", "performance", "active", 1, 0.0, vec!["load", "k6"]),
            ("OAuth2 PKCE Token Exchange", "security", "completed", 2, 75.50, vec!["oauth2", "api"]),
            ("Multipart & Binary Checksum Check", "storage", "active", 3, 29.0, vec!["files", "binary"]),
            ("XML & Content Negotiation Probe", "api", "paused", 4, 15.0, vec!["xml", "rest"]),
        ];
        for (title, cat, status, prio, amount, tags) in samples {
            let etag = format!("\"{}\"", &sha256_hex(title.as_bytes())[..16]);
            let tags_vec: Vec<String> = tags.into_iter().map(String::from).collect();
            sqlx::query(
                r#"
                INSERT INTO test_items (namespace, title, category, status, priority, amount, tags, metadata, etag)
                VALUES ('default', $1, $2, $3, $4, $5, $6, '{"seeded":true}'::jsonb, $7)
                "#,
            )
            .bind(title)
            .bind(cat)
            .bind(status)
            .bind(prio)
            .bind(amount)
            .bind(&tags_vec)
            .bind(&etag)
            .execute(db)
            .await?;
        }
    }

    // 6. Seed default message queue if empty
    let q_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM message_queues")
        .fetch_one(db)
        .await?;
    if q_count == 0 {
        sqlx::query(
            r#"
            INSERT INTO message_queues (namespace, name, description, max_retries, visibility_timeout_secs, dlq_enabled)
            VALUES ('default', 'orders-events', 'Default durable queue for event-driven & DLQ testing', 3, 30, true)
            ON CONFLICT DO NOTHING
            "#,
        )
        .execute(db)
        .await?;
    }

    Ok(())
}
