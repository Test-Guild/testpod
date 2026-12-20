# TestPod — All-in-One Automated Testing Sandbox

TestPod is a self-contained, TLS-hardened testing platform built with **Rust (Axum 0.8 + SQLx + async-graphql + Rustls)**, **PostgreSQL 17**, **TypeScript (React 19 + Vite 7 + React Router v7 + Tailwind CSS v4)**, **RabbitMQ**, **Redis**, **Mailpit**, **Prometheus**, and **Grafana**.

Every service in [compose.yml](file:///Users/bogireddy/Desktop/testpod/compose.yml) has **zero hard `depends_on`**, so UI testers, API testers, and load testers can start **any single service independently** or the **entire stack at once**.

---

## Independent Startup Commands (Podman or Docker)

```bash
# First-time setup (TLS Root CA + server/client certs + .env)
./scripts/generate-certs.sh ./certs
cp .env.example .env

# Option A: Start EVERYTHING at once (Core + RabbitMQ + Redis + Mailpit + Prometheus + Grafana)
make up-all

# Option B: Start Core Platform only (Postgres + API + Web + HTTPS Gateway)
make up-core

# Option C: Start ANY single service completely independently!
make up-web     # Web UI only              -> http://localhost:5173
make up-api     # Rust API only            -> https://localhost:9443 (auto-reconnects when Postgres starts)
make up-db      # PostgreSQL only          -> localhost:5432
make up-mq      # RabbitMQ + Redis only    -> AMQP :5672 / UI :15672 | Redis :6379
make up-mail    # Mailpit SMTP + UI only   -> SMTP :1025 / UI :8025
make up-obs     # Prometheus + Grafana     -> Prometheus :9090 / Grafana :3000
```

> **Note:** On startup without PostgreSQL, `testpod-api` stays healthy on `/healthz`, reports `postgres: error` on `/readyz`, and automatically connects, migrates, and seeds as soon as `postgres` comes online.

---

## Service Ports & Built-in Credentials

| Service | Direct URL / Port | Gateway URL | Credentials |
|---|---|---|---|
| **Web UI (TS + React 19)** | `http://localhost:5173` | `https://localhost:8443` | — |
| **Rust API (HTTPS / Rustls)** | `https://localhost:9443` | `https://localhost:8443/api` | See Auth table below |
| **GraphQL & GraphiQL IDE** | `https://localhost:9443/graphql` | `https://localhost:8443/graphql` | Optional `Authorization` / `X-API-Key` |
| **SOAP 1.1/1.2 + WSDL** | `https://localhost:9443/soap?wsdl` | `https://localhost:8443/soap?wsdl` | — |
| **PostgreSQL 17** | `localhost:5432` | *(internal)* | `testpod_app` / `testpod_strong_secret_change_me` |
| **RabbitMQ (AMQP + UI)** | `amqp://localhost:5672` / `http://localhost:15672` | — | `testpod` / `TestPod@123` |
| **Redis (Streams / KV)** | `redis://localhost:6379` | — | *(no password in local lab)* |
| **Mailpit (SMTP + Web UI)** | `smtp://localhost:1025` / `http://localhost:8025` | — | — |
| **Prometheus** | `http://localhost:9090` | — | — |
| **Grafana** | `http://localhost:3000` | — | `admin` / `TestPod@123` |

### Built-in API Practice Credentials

| Mechanism | Credentials / Header |
|---|---|
| **Basic / Digest / Form / OAuth User** | `tester` / `TestPod@123` |
| **Admin User** | `admin@testpod.local` / `Admin@TestPod123!` |
| **Demo API Key** | `X-API-Key: tpk_demo_testpod_key_2026` |
| **OAuth2 Confidential Client** | `testpod-confidential` / `testpod-oauth-secret` |
| **OAuth2 Public PKCE Client** | `testpod-public-pkce` |
| **HMAC Default Secret** | `testpod-hmac-webhook-secret-change-me` |
| **Load Test Rate-Limit Bypass** | `X-Load-Test-Bypass: testpod-load-bypass-token` |

> **HTTP `TRACE` note:** Nginx blocks `TRACE` at the reverse proxy layer (`405 Not Allowed`). Send `TRACE` requests directly to the Rust TLS API on `https://localhost:9443/api/v1/methods`.

---

## Feature Coverage

### UI Automation Labs (`/lab/*`)
- **Navigation & Routing (`/lab/navigation`)**: SPA links, full reloads, query params, hash anchors, 2s delayed redirect, HTTP 302 redirect, back/forward, 404 route.
- **Forms & Textboxes (`/lab/forms`)**: Text, password toggle, email, number, tel, url, readonly/disabled, debounced autocomplete, textarea counter, 6-digit OTP, `contenteditable`.
- **Radios, Checkboxes & Dropdowns (`/lab/controls`)**: Standard & card radios, tri-state checkbox tree, ARIA switches, native `<select>` & `<select multiple>`, cascading Country → State → City, custom searchable combobox.
- **Alerts & Modals (`/lab/dialogs`)**: `alert()`, `confirm()`, `prompt()`, `beforeunload`, HTML5 `<dialog>`, stacked 2-level ARIA modals, slide-over drawer, native `popover`, toast stack.
- **Iframes & Windows (`/lab/frames`)**: Same-origin iframe, 2-level nested iframe, sandboxed iframe, `postMessage`, `window.open()` popup, `target="_blank"`, `BroadcastChannel`.
- **Auth & Storage (`/lab/auth`)**: Basic Auth challenge, Digest Auth, JWT login/refresh/logout, HttpOnly Cookie session, API Keys, interactive OAuth2 + PKCE flow, `localStorage` / `sessionStorage` / Cookies / `IndexedDB` inspector.
- **Tables & Files (`/lab/tables-files`)**: Postgres-backed sortable/filterable/paginated table, ETag inline updates, bulk delete, drag-and-drop multipart upload, binary & sample downloads.
- **Interactions, Shadow DOM & Media (`/lab/interactions`)**: Drag & Drop Kanban, sliders/dates/color, double-click, right-click context menu, hover menu, delayed/stale elements, Open & Closed Shadow DOM, `<canvas>` pad, clickable `<svg>`, `<audio>` events, Clipboard, Geolocation, Keyboard inspector.
- **Global Controls**: **Stable IDs / Dynamic IDs** toggle, **Namespace** (`X-Test-Namespace`) isolation switcher, Dark/Light theme.

### API, Messaging & Load Studio (`/studio/*`)
- **REST Endpoint Generator & Runner (`/studio/api-generator`)**: Create custom Postgres-backed routes under `/mock/{namespace}/{slug}` supporting `GET`, `POST`, `PUT`, `PATCH`, `DELETE`, `OPTIONS`, `HEAD`, `TRACE`, all auth schemes, JSON/XML/Text/CSV/Form/Multipart/Binary payloads, custom latency/status/headers, and stateful CRUD + `curl` / `Playwright` / `k6` snippet exporter.
- **GraphQL & Message Queue Studio (`/studio/graphql-queue`)**: Durable Postgres `SKIP LOCKED` queues (publish, batch, priority, delay, `dedup_key`, consume, ACK/NACK, DLQ, replay, purge, SSE stream) + interactive GraphQL Studio (depth/complexity limits, built-in GraphiQL at `/graphql`).
- **SOAP / WSDL & Webhooks Lab (`/studio/soap-webhooks`)**: Real SOAP 1.1/1.2 XML parser (`GetOrderStatus`, `CalculateTotal`, SOAP Faults, `/soap?wsdl`) + HMAC-SHA256 Webhook subscription & delivery simulator (`/api/v1/webhooks`).
- **Load, Chaos & Live Logs (`/studio/load-chaos`)**: Status codes, bounded delays, flaky failures, large payloads, SSE, WebSockets, Postgres audit logs, namespace purge.

---

## Specifications & Practice Scripts

| File | Purpose |
|---|---|
| [specs/openapi.yaml](file:///Users/bogireddy/Desktop/testpod/specs/openapi.yaml) | OpenAPI 3.1.0 spec (also live JSON at `GET /api/v1/openapi.json`) |
| [specs/schema.graphql](file:///Users/bogireddy/Desktop/testpod/specs/schema.graphql) | GraphQL SDL schema (also live at `GET /graphql/schema.sdl`) |
| [specs/graphql-operations.graphql](file:///Users/bogireddy/Desktop/testpod/specs/graphql-operations.graphql) | Ready-to-run GraphQL queries & mutations |
| [specs/queues-asyncapi.yaml](file:///Users/bogireddy/Desktop/testpod/specs/queues-asyncapi.yaml) | AsyncAPI 3.0 spec for durable message queues & SSE events |
| [specs/testpod.proto](file:///Users/bogireddy/Desktop/testpod/specs/testpod.proto) | Proto3 gRPC contract for `grpcurl` / Postman / k6 gRPC |
| [specs/USAGE_GUIDE.md](file:///Users/bogireddy/Desktop/testpod/specs/USAGE_GUIDE.md) | Tester quickstart playbook |
| [scripts/practice/playwright-ui-smoke.spec.ts](file:///Users/bogireddy/Desktop/testpod/scripts/practice/playwright-ui-smoke.spec.ts) | Playwright UI smoke suite |
| [scripts/practice/api-auth-matrix.sh](file:///Users/bogireddy/Desktop/testpod/scripts/practice/api-auth-matrix.sh) | End-to-end REST, Auth & Dynamic Generator smoke script |
| [scripts/practice/k6-load-test.js](file:///Users/bogireddy/Desktop/testpod/scripts/practice/k6-load-test.js) | k6 load test script |

---

## GitHub Actions CI/CD & Container Registry (`ghcr.io`)

Each application has its own independent workflow pushing to **GitHub Container Registry (`ghcr.io`)** using Buildx, GitHub Actions layer caching (`type=gha`), and semantic/branch/SHA tagging. **No extra secrets are required** — workflows authenticate automatically using the built-in `GITHUB_TOKEN` (`packages: write`).

| Workflow | Image Published | Trigger Paths |
|---|---|---|
| [.github/workflows/ci.yml](file:///Users/bogireddy/Desktop/testpod/.github/workflows/ci.yml) | *(tests only)* | Rust `cargo test`, TS `npm run build`, Compose validation |
| [.github/workflows/docker-api.yml](file:///Users/bogireddy/Desktop/testpod/.github/workflows/docker-api.yml) | `ghcr.io/test-guild/testpod-api` | `backend/**` or manual dispatch |
| [.github/workflows/docker-web.yml](file:///Users/bogireddy/Desktop/testpod/.github/workflows/docker-web.yml) | `ghcr.io/test-guild/testpod-web` | `frontend/**` or manual dispatch |
| [.github/workflows/docker-proxy.yml](file:///Users/bogireddy/Desktop/testpod/.github/workflows/docker-proxy.yml) | `ghcr.io/test-guild/testpod-proxy` | `infra/nginx/**` or manual dispatch |
| [.github/workflows/release-all.yml](file:///Users/bogireddy/Desktop/testpod/.github/workflows/release-all.yml) | All 3 images in matrix | `v*` git tags or manual dispatch |

Pull requests automatically **build without pushing** to verify Dockerfiles. Pushes to `main`/`master` or `v*` tags automatically publish to `ghcr.io`.
