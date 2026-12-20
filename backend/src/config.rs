use std::env;

#[derive(Clone, Debug)]
pub struct Config {
    pub api_port: u16,
    pub api_tls_port: u16,
    pub database_url: String,
    pub jwt_secret: String,
    pub hmac_default_secret: String,
    pub basic_auth_user: String,
    pub basic_auth_pass: String,
    pub admin_email: String,
    pub admin_password: String,
    pub tls_enabled: bool,
    pub tls_cert_path: String,
    pub tls_key_path: String,
    pub rate_limit_per_sec: u64,
    pub rate_limit_burst: u64,
    pub load_test_bypass_token: String,
    pub cors_allow_origins: Vec<String>,
}

impl Config {
    pub fn from_env() -> Self {
        dotenvy::dotenv().ok();

        let cors_raw = env::var("CORS_ALLOW_ORIGINS").unwrap_or_else(|_| {
            "https://localhost:8443,https://localhost:5173,http://localhost:5173".to_string()
        });
        let cors_allow_origins = cors_raw
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        Self {
            api_port: env::var("API_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8080),
            api_tls_port: env::var("API_TLS_PORT")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(8443),
            database_url: env::var("DATABASE_URL").unwrap_or_else(|_| {
                "postgres://testpod_app:testpod_strong_secret_change_me@localhost:5432/testpod?sslmode=disable"
                    .to_string()
            }),
            jwt_secret: env::var("JWT_SECRET")
                .unwrap_or_else(|_| "super-secret-jwt-signing-key-min-32-chars-change-me".to_string()),
            hmac_default_secret: env::var("HMAC_DEFAULT_SECRET")
                .unwrap_or_else(|_| "testpod-hmac-webhook-secret-change-me".to_string()),
            basic_auth_user: env::var("BASIC_AUTH_USER").unwrap_or_else(|_| "tester".to_string()),
            basic_auth_pass: env::var("BASIC_AUTH_PASS").unwrap_or_else(|_| "TestPod@123".to_string()),
            admin_email: env::var("ADMIN_EMAIL").unwrap_or_else(|_| "admin@testpod.local".to_string()),
            admin_password: env::var("ADMIN_PASSWORD").unwrap_or_else(|_| "Admin@TestPod123!".to_string()),
            tls_enabled: env::var("TLS_ENABLED")
                .map(|v| v != "false" && v != "0")
                .unwrap_or(true),
            tls_cert_path: env::var("TLS_CERT_PATH")
                .unwrap_or_else(|_| "/etc/testpod/certs/fullchain.crt".to_string()),
            tls_key_path: env::var("TLS_KEY_PATH")
                .unwrap_or_else(|_| "/etc/testpod/certs/server.key".to_string()),
            rate_limit_per_sec: env::var("RATE_LIMIT_PER_SEC")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(200),
            rate_limit_burst: env::var("RATE_LIMIT_BURST")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(400),
            load_test_bypass_token: env::var("LOAD_TEST_BYPASS_TOKEN")
                .unwrap_or_else(|_| "testpod-load-bypass-token".to_string()),
            cors_allow_origins,
        }
    }
}
