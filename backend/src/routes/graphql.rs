use std::time::Duration;

use async_graphql::{
    Context, EmptySubscription, InputObject, Object, Result as GqlResult, Schema, SimpleObject,
    http::GraphiQLSource,
};
use async_graphql_axum::{GraphQLRequest, GraphQLResponse};
use axum::extract::Extension;
use axum::http::HeaderMap;
use axum::response::{Html, IntoResponse};
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

use crate::auth::authenticate_request;
use crate::routes::payloads::extract_namespace;
use crate::routes::queues::{
    CreateQueueReq, NackReq, PublishMessageItem, ack_message_db, consume_messages_db,
    create_queue_db, fetch_queues_for_ns, nack_message_db, publish_messages_db,
};
use crate::security::crypto::sha256_hex;
use crate::state::AppState;

pub type TestPodSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

pub struct GqlRequestContext {
    pub namespace: String,
    pub headers: HeaderMap,
}

pub fn build_schema(state: AppState) -> TestPodSchema {
    Schema::build(QueryRoot, MutationRoot, EmptySubscription)
        .data(state)
        .limit_depth(10)
        .limit_complexity(100)
        .finish()
}

pub async fn graphiql() -> impl IntoResponse {
    Html(GraphiQLSource::build().endpoint("/graphql").finish())
}

pub async fn schema_sdl(Extension(schema): Extension<TestPodSchema>) -> impl IntoResponse {
    (
        [(axum::http::header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        schema.sdl(),
    )
}

pub async fn graphql_handler(
    Extension(schema): Extension<TestPodSchema>,
    headers: HeaderMap,
    req: GraphQLRequest,
) -> GraphQLResponse {
    let ns = extract_namespace(&headers);
    let gql_req = req.into_inner().data(GqlRequestContext {
        namespace: ns,
        headers,
    });
    schema.execute(gql_req).await.into()
}

#[derive(SimpleObject)]
pub struct HealthInfo {
    pub status: String,
    pub postgres: String,
    pub namespace: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(SimpleObject)]
pub struct GqlAuthInfo {
    pub scheme: String,
    pub subject: String,
    pub username: Option<String>,
    pub role: String,
    pub scopes: Vec<String>,
}

#[derive(SimpleObject)]
pub struct GqlTestItem {
    pub id: Uuid,
    pub namespace: String,
    pub title: String,
    pub category: String,
    pub status: String,
    pub priority: i32,
    pub amount: f64,
    pub tags: Vec<String>,
    pub etag: String,
    pub created_at: DateTime<Utc>,
}

#[derive(SimpleObject)]
pub struct GqlQueue {
    pub id: Uuid,
    pub namespace: String,
    pub name: String,
    pub description: String,
    pub max_retries: i32,
    pub visibility_timeout_secs: i32,
    pub dlq_enabled: bool,
    pub ready_count: i64,
    pub inflight_count: i64,
    pub acked_count: i64,
    pub dlq_count: i64,
}

#[derive(SimpleObject)]
pub struct GqlQueueMessage {
    pub id: Uuid,
    pub queue_id: Uuid,
    pub payload_json: String,
    pub status: String,
    pub priority: i32,
    pub attempts: i32,
    pub max_retries: i32,
    pub dedup_key: Option<String>,
    pub correlation_id: Option<String>,
    pub receipt_handle: Option<String>,
    pub last_error: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(SimpleObject)]
pub struct GqlDynamicEndpoint {
    pub id: Uuid,
    pub namespace: String,
    pub slug: String,
    pub mock_url: String,
    pub name: String,
    pub auth_type: String,
    pub response_format: String,
    pub status_code: i32,
    pub stateful_crud: bool,
}

#[derive(SimpleObject)]
pub struct GqlAuditLog {
    pub id: i64,
    pub method: String,
    pub path: String,
    pub auth_scheme: String,
    pub status_code: i32,
    pub duration_ms: f64,
    pub created_at: DateTime<Utc>,
}

#[derive(InputObject)]
pub struct CreateItemInput {
    pub title: String,
    #[graphql(default = "general")]
    pub category: String,
    #[graphql(default = "active")]
    pub status: String,
    #[graphql(default = 3)]
    pub priority: i32,
    #[graphql(default = 0.0)]
    pub amount: f64,
    #[graphql(default)]
    pub tags: Vec<String>,
}

#[derive(InputObject)]
pub struct UpdateItemInput {
    pub title: Option<String>,
    pub category: Option<String>,
    pub status: Option<String>,
    pub priority: Option<i32>,
    pub amount: Option<f64>,
}

#[derive(InputObject)]
pub struct CreateQueueInput {
    pub name: String,
    #[graphql(default = "")]
    pub description: String,
    #[graphql(default = 3)]
    pub max_retries: i32,
    #[graphql(default = 30)]
    pub visibility_timeout_secs: i32,
    #[graphql(default = true)]
    pub dlq_enabled: bool,
}

pub struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn health(&self, ctx: &Context<'_>) -> GqlResult<HealthInfo> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let pg_ok = sqlx::query_scalar::<_, i32>("SELECT 1")
            .fetch_one(&state.db)
            .await
            .is_ok();
        Ok(HealthInfo {
            status: if pg_ok { "ok" } else { "degraded" }.to_string(),
            postgres: if pg_ok { "connected" } else { "error" }.to_string(),
            namespace: rctx.namespace.clone(),
            timestamp: Utc::now(),
        })
    }

    async fn echo(
        &self,
        message: String,
        #[graphql(default = 0)] delay_ms: u64,
    ) -> String {
        if delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(delay_ms.min(5000))).await;
        }
        message
    }

    async fn me(&self, ctx: &Context<'_>) -> GqlResult<GqlAuthInfo> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let auth = authenticate_request(
            state,
            "any",
            &axum::http::Method::POST,
            "/graphql",
            &rctx.headers,
            "",
            &[],
        )
        .await
        .map_err(|e| async_graphql::Error::new(format!("{e:?}")))?;

        Ok(GqlAuthInfo {
            scheme: auth.scheme,
            subject: auth.subject,
            username: auth.username,
            role: auth.role,
            scopes: auth.scopes,
        })
    }

    async fn items(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 20)] limit: i64,
        search: Option<String>,
        status: Option<String>,
        category: Option<String>,
    ) -> GqlResult<Vec<GqlTestItem>> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let search_pat = search.map(|s| format!("%{}%", s.trim().to_lowercase()));
        let rows = sqlx::query(
            r#"
            SELECT id, namespace, title, category, status, priority, amount, tags, etag, created_at
            FROM test_items
            WHERE namespace = $1
              AND ($2::text IS NULL OR LOWER(title) LIKE $2)
              AND ($3::text IS NULL OR status = $3)
              AND ($4::text IS NULL OR category = $4)
            ORDER BY created_at DESC
            LIMIT $5
            "#,
        )
        .bind(&rctx.namespace)
        .bind(&search_pat)
        .bind(&status)
        .bind(&category)
        .bind(limit.clamp(1, 100))
        .fetch_all(&state.db)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| GqlTestItem {
                id: r.get("id"),
                namespace: r.get("namespace"),
                title: r.get("title"),
                category: r.get("category"),
                status: r.get("status"),
                priority: r.get("priority"),
                amount: r.get("amount"),
                tags: r.get("tags"),
                etag: r.get("etag"),
                created_at: r.get("created_at"),
            })
            .collect())
    }

    async fn item(&self, ctx: &Context<'_>, id: Uuid) -> GqlResult<Option<GqlTestItem>> {
        let state = ctx.data::<AppState>()?;
        let row = sqlx::query(
            "SELECT id, namespace, title, category, status, priority, amount, tags, etag, created_at FROM test_items WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&state.db)
        .await?;

        Ok(row.map(|r| GqlTestItem {
            id: r.get("id"),
            namespace: r.get("namespace"),
            title: r.get("title"),
            category: r.get("category"),
            status: r.get("status"),
            priority: r.get("priority"),
            amount: r.get("amount"),
            tags: r.get("tags"),
            etag: r.get("etag"),
            created_at: r.get("created_at"),
        }))
    }

    async fn queues(&self, ctx: &Context<'_>) -> GqlResult<Vec<GqlQueue>> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let list = fetch_queues_for_ns(&state.db, &rctx.namespace)
            .await
            .map_err(|e| async_graphql::Error::new(format!("{e:?}")))?;
        Ok(list
            .into_iter()
            .map(|q| GqlQueue {
                id: q.id,
                namespace: q.namespace,
                name: q.name,
                description: q.description,
                max_retries: q.max_retries,
                visibility_timeout_secs: q.visibility_timeout_secs,
                dlq_enabled: q.dlq_enabled,
                ready_count: q.ready_count,
                inflight_count: q.inflight_count,
                acked_count: q.acked_count,
                dlq_count: q.dlq_count,
            })
            .collect())
    }

    async fn queue_messages(
        &self,
        ctx: &Context<'_>,
        queue_name: String,
        status: Option<String>,
        #[graphql(default = 30)] limit: i64,
    ) -> GqlResult<Vec<GqlQueueMessage>> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let rows = sqlx::query(
            r#"
            SELECT m.*
            FROM queue_messages m
            JOIN message_queues q ON q.id = m.queue_id
            WHERE q.namespace = $1 AND q.name = $2
              AND ($3::text IS NULL OR m.status = $3)
            ORDER BY m.created_at DESC
            LIMIT $4
            "#,
        )
        .bind(&rctx.namespace)
        .bind(queue_name.trim().to_lowercase())
        .bind(status.as_deref().filter(|s| !s.is_empty()))
        .bind(limit.clamp(1, 100))
        .fetch_all(&state.db)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let p: serde_json::Value = r.get("payload");
                GqlQueueMessage {
                    id: r.get("id"),
                    queue_id: r.get("queue_id"),
                    payload_json: p.to_string(),
                    status: r.get("status"),
                    priority: r.get("priority"),
                    attempts: r.get("attempts"),
                    max_retries: r.get("max_retries"),
                    dedup_key: r.get("dedup_key"),
                    correlation_id: r.get("correlation_id"),
                    receipt_handle: r.get("receipt_handle"),
                    last_error: r.get("last_error"),
                    created_at: r.get("created_at"),
                }
            })
            .collect())
    }

    async fn dynamic_endpoints(&self, ctx: &Context<'_>) -> GqlResult<Vec<GqlDynamicEndpoint>> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let rows = sqlx::query(
            "SELECT id, namespace, slug, name, auth_type, response_format, status_code, stateful_crud FROM dynamic_endpoints WHERE namespace = $1 ORDER BY updated_at DESC",
        )
        .bind(&rctx.namespace)
        .fetch_all(&state.db)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| {
                let ns: String = r.get("namespace");
                let slug: String = r.get("slug");
                let mock_url = format!("/mock/{ns}/{slug}");
                GqlDynamicEndpoint {
                    id: r.get("id"),
                    namespace: ns,
                    slug,
                    mock_url,
                    name: r.get("name"),
                    auth_type: r.get("auth_type"),
                    response_format: r.get("response_format"),
                    status_code: r.get("status_code"),
                    stateful_crud: r.get("stateful_crud"),
                }
            })
            .collect())
    }

    async fn audit_logs(
        &self,
        ctx: &Context<'_>,
        #[graphql(default = 25)] limit: i64,
    ) -> GqlResult<Vec<GqlAuditLog>> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let rows = sqlx::query(
            "SELECT id, method, path, auth_scheme, status_code, duration_ms, created_at FROM request_audit_logs WHERE namespace = $1 ORDER BY id DESC LIMIT $2",
        )
        .bind(&rctx.namespace)
        .bind(limit.clamp(1, 100))
        .fetch_all(&state.db)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| GqlAuditLog {
                id: r.get("id"),
                method: r.get("method"),
                path: r.get("path"),
                auth_scheme: r.get("auth_scheme"),
                status_code: r.get("status_code"),
                duration_ms: r.get("duration_ms"),
                created_at: r.get("created_at"),
            })
            .collect())
    }
}

pub struct MutationRoot;

#[Object]
impl MutationRoot {
    async fn create_item(
        &self,
        ctx: &Context<'_>,
        input: CreateItemInput,
    ) -> GqlResult<GqlTestItem> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let etag = format!(
            "\"{}\"",
            &sha256_hex(format!("{}-{}", input.title, Utc::now().timestamp_nanos_opt().unwrap_or(0)).as_bytes())[..16]
        );
        let row = sqlx::query(
            r#"
            INSERT INTO test_items (namespace, title, category, status, priority, amount, tags, metadata, etag)
            VALUES ($1, $2, $3, $4, $5, $6, $7, '{"source":"graphql"}'::jsonb, $8)
            RETURNING id, namespace, title, category, status, priority, amount, tags, etag, created_at
            "#,
        )
        .bind(&rctx.namespace)
        .bind(input.title.trim())
        .bind(&input.category)
        .bind(&input.status)
        .bind(input.priority.clamp(1, 5))
        .bind(input.amount)
        .bind(&input.tags)
        .bind(&etag)
        .fetch_one(&state.db)
        .await?;

        Ok(GqlTestItem {
            id: row.get("id"),
            namespace: row.get("namespace"),
            title: row.get("title"),
            category: row.get("category"),
            status: row.get("status"),
            priority: row.get("priority"),
            amount: row.get("amount"),
            tags: row.get("tags"),
            etag: row.get("etag"),
            created_at: row.get("created_at"),
        })
    }

    async fn update_item(
        &self,
        ctx: &Context<'_>,
        id: Uuid,
        input: UpdateItemInput,
    ) -> GqlResult<GqlTestItem> {
        let state = ctx.data::<AppState>()?;
        let existing = sqlx::query(
            "SELECT title, category, status, priority, amount FROM test_items WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| async_graphql::Error::new("Item not found"))?;

        let title = input.title.unwrap_or_else(|| existing.get("title"));
        let category = input.category.unwrap_or_else(|| existing.get("category"));
        let status = input.status.unwrap_or_else(|| existing.get("status"));
        let priority = input.priority.unwrap_or_else(|| existing.get("priority"));
        let amount = input.amount.unwrap_or_else(|| existing.get("amount"));
        let new_etag = format!(
            "\"{}\"",
            &sha256_hex(format!("{title}-{}", Utc::now().timestamp_nanos_opt().unwrap_or(0)).as_bytes())[..16]
        );

        let row = sqlx::query(
            r#"
            UPDATE test_items SET title = $2, category = $3, status = $4, priority = $5, amount = $6, etag = $7, updated_at = now()
            WHERE id = $1
            RETURNING id, namespace, title, category, status, priority, amount, tags, etag, created_at
            "#,
        )
        .bind(id)
        .bind(title)
        .bind(category)
        .bind(status)
        .bind(priority.clamp(1, 5))
        .bind(amount)
        .bind(&new_etag)
        .fetch_one(&state.db)
        .await?;

        Ok(GqlTestItem {
            id: row.get("id"),
            namespace: row.get("namespace"),
            title: row.get("title"),
            category: row.get("category"),
            status: row.get("status"),
            priority: row.get("priority"),
            amount: row.get("amount"),
            tags: row.get("tags"),
            etag: row.get("etag"),
            created_at: row.get("created_at"),
        })
    }

    async fn delete_item(&self, ctx: &Context<'_>, id: Uuid) -> GqlResult<bool> {
        let state = ctx.data::<AppState>()?;
        let res = sqlx::query("DELETE FROM test_items WHERE id = $1")
            .bind(id)
            .execute(&state.db)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    async fn create_queue(
        &self,
        ctx: &Context<'_>,
        input: CreateQueueInput,
    ) -> GqlResult<GqlQueue> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let q = create_queue_db(
            &state.db,
            &rctx.namespace,
            CreateQueueReq {
                name: input.name,
                description: input.description,
                max_retries: input.max_retries,
                visibility_timeout_secs: input.visibility_timeout_secs,
                dlq_enabled: input.dlq_enabled,
            },
        )
        .await
        .map_err(|e| async_graphql::Error::new(format!("{e:?}")))?;

        Ok(GqlQueue {
            id: q.id,
            namespace: q.namespace,
            name: q.name,
            description: q.description,
            max_retries: q.max_retries,
            visibility_timeout_secs: q.visibility_timeout_secs,
            dlq_enabled: q.dlq_enabled,
            ready_count: q.ready_count,
            inflight_count: q.inflight_count,
            acked_count: q.acked_count,
            dlq_count: q.dlq_count,
        })
    }

    async fn publish_message(
        &self,
        ctx: &Context<'_>,
        queue_name: String,
        payload_json: String,
        #[graphql(default = 5)] priority: i32,
        #[graphql(default = 0)] delay_secs: i64,
        dedup_key: Option<String>,
        correlation_id: Option<String>,
    ) -> GqlResult<GqlQueueMessage> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let payload: serde_json::Value = serde_json::from_str(&payload_json)
            .map_err(|e| async_graphql::Error::new(format!("Invalid payload_json: {e}")))?;

        let msgs = publish_messages_db(
            &state.db,
            &rctx.namespace,
            &queue_name,
            vec![PublishMessageItem {
                payload,
                headers: serde_json::json!({ "source": "graphql" }),
                priority,
                delay_secs,
                dedup_key,
                correlation_id,
            }],
        )
        .await
        .map_err(|e| async_graphql::Error::new(format!("{e:?}")))?;

        let m = msgs
            .into_iter()
            .next()
            .ok_or_else(|| async_graphql::Error::new("Duplicate dedup_key ignored"))?;
        Ok(GqlQueueMessage {
            id: m.id,
            queue_id: m.queue_id,
            payload_json: m.payload.to_string(),
            status: m.status,
            priority: m.priority,
            attempts: m.attempts,
            max_retries: m.max_retries,
            dedup_key: m.dedup_key,
            correlation_id: m.correlation_id,
            receipt_handle: m.receipt_handle,
            last_error: m.last_error,
            created_at: m.created_at,
        })
    }

    async fn consume_message(
        &self,
        ctx: &Context<'_>,
        queue_name: String,
    ) -> GqlResult<Option<GqlQueueMessage>> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let msgs = consume_messages_db(&state.db, &rctx.namespace, &queue_name, 1, None)
            .await
            .map_err(|e| async_graphql::Error::new(format!("{e:?}")))?;

        Ok(msgs.into_iter().next().map(|m| GqlQueueMessage {
            id: m.id,
            queue_id: m.queue_id,
            payload_json: m.payload.to_string(),
            status: m.status,
            priority: m.priority,
            attempts: m.attempts,
            max_retries: m.max_retries,
            dedup_key: m.dedup_key,
            correlation_id: m.correlation_id,
            receipt_handle: m.receipt_handle,
            last_error: m.last_error,
            created_at: m.created_at,
        }))
    }

    async fn ack_message(
        &self,
        ctx: &Context<'_>,
        queue_name: String,
        id: Uuid,
        receipt_handle: Option<String>,
    ) -> GqlResult<GqlQueueMessage> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let m = ack_message_db(
            &state.db,
            &rctx.namespace,
            &queue_name,
            id,
            receipt_handle.as_deref(),
        )
        .await
        .map_err(|e| async_graphql::Error::new(format!("{e:?}")))?;

        Ok(GqlQueueMessage {
            id: m.id,
            queue_id: m.queue_id,
            payload_json: m.payload.to_string(),
            status: m.status,
            priority: m.priority,
            attempts: m.attempts,
            max_retries: m.max_retries,
            dedup_key: m.dedup_key,
            correlation_id: m.correlation_id,
            receipt_handle: m.receipt_handle,
            last_error: m.last_error,
            created_at: m.created_at,
        })
    }

    async fn nack_message(
        &self,
        ctx: &Context<'_>,
        queue_name: String,
        id: Uuid,
        error: Option<String>,
        #[graphql(default = false)] force_dlq: bool,
    ) -> GqlResult<GqlQueueMessage> {
        let state = ctx.data::<AppState>()?;
        let rctx = ctx.data::<GqlRequestContext>()?;
        let m = nack_message_db(
            &state.db,
            &rctx.namespace,
            &queue_name,
            id,
            NackReq {
                receipt_handle: None,
                error,
                delay_secs: 0,
                force_dlq,
            },
        )
        .await
        .map_err(|e| async_graphql::Error::new(format!("{e:?}")))?;

        Ok(GqlQueueMessage {
            id: m.id,
            queue_id: m.queue_id,
            payload_json: m.payload.to_string(),
            status: m.status,
            priority: m.priority,
            attempts: m.attempts,
            max_retries: m.max_retries,
            dedup_key: m.dedup_key,
            correlation_id: m.correlation_id,
            receipt_handle: m.receipt_handle,
            last_error: m.last_error,
            created_at: m.created_at,
        })
    }
}
