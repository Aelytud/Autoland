# Autoland – Implementation Plan

This plan translates the [Product & Domain Concept](concept.md) and [Technical Architecture](architecture.md) into sequential milestones (**M0–M4**) with concrete work packages and verifiable acceptance criteria (*Definition of Done*).

---

## Milestone Overview

| Milestone | Focus | Dependency |
|---|---|---|
| **M0 – Foundation & Repo Setup** | Rust Cargo workspace, YAML schema & CLI, Nuxt 4 Kronos skeleton, Helm chart skeleton & CI | – |
| **M1 – Core Auth, Authentik Engine & YAML Overlay** | `autoland-auth` (OIDC + chunked AEAD cookies, `trusted-proxy`, `dev`), `autoland-authentik`, icon proxy & core `/api/v1` | M0 |
| **M2 – Kronos Portal Frontend (`autoland-web`)** | Topbar + Search-Focus UI, Command Palette (`Cmd/Ctrl+K`), Grid/Compact views, `localStorage` pins/recents | M1 |
| **M3 – Live Health Checks, Widgets & Observability** | `autoland-health` SSRF-safe prober, per-user SSE stream, Greeting & Keto widgets, Prometheus `/metrics` | M2 |
| **M4 – Hardening, Documentation & Release Readiness** | CSRF/rate-limit/NetPol hardening, full setup guides, multi-arch GHCR builds & OCI Helm release | M3 |

---

## M0 – Foundation & Repo Setup

**Goal:** Establish a clean repository foundation covering the Rust workspace, typed YAML configuration + JSON Schema, Nuxt 4 frontend skeleton, Helm chart skeleton, example configs, and automated CI checks.

### Work Packages

1. **Rust Cargo Workspace (`Cargo.toml`, `crates/`):**
   - Create crates: `autoland-config`, `autoland-auth`, `autoland-authentik`, `autoland-health`, `autoland-server`, `autoland-cli`.
   - Implement unified CLI (`autoland serve | validate-config | schema`) in `autoland-cli` with structured JSON/pretty `tracing` initialization.
2. **Typed Configuration & Schema (`crates/autoland-config`):**
   - Define `AppConfig` structs with `serde` defaults and `schemars::JsonSchema` derives (`portal`, `auth`, `authentik`, `overrides`, `bookmarks`, `health`, `widgets`).
   - Implement `autoland validate-config` (YAML + semantic validation) and `autoland schema` (deterministic JSON Schema export).
3. **Frontend Skeleton (`web/`):**
   - Initialize Nuxt 4 + TypeScript (`strict: true`, `ssr: false`) with `@nuxt/ui` v4 and Tailwind CSS v4.
   - Configure `Kronos` visual tokens (`#09090b`, `#121216`, `#18181f`, `emerald` primary, `zinc` neutral) and Nitro `/api` + `/auth` proxy routing to `autoland-server`.
4. **Helm Chart & Examples (`deploy/charts/autoland/`, `examples/`):**
   - Create Helm chart skeleton (`Chart.yaml`, `values.yaml`, base `ConfigMap`, `Deployment`, `Service`, `Ingress`/`HTTPRoute` templates).
   - Add example configs in `examples/` (`autoland.oidc.yaml`, `autoland.trusted-proxy.yaml`, `autoland.dev.yaml`).
5. **Local Dev Guide & CI (`.github/workflows/ci.yml`, `docs/local-dev.md`):**
   - Write `docs/local-dev.md` for running `autoland serve --mode dev` + `npm run dev` locally.
   - Add CI jobs for `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`, schema drift check, `nuxt typecheck` & `nuxt build`, and `helm lint` / `helm template`.

### Acceptance Criteria (Definition of Done)

- `autoland validate-config` validates all files in `examples/` with exit code `0`.
- `autoland schema` generates deterministic JSON Schema output verified in CI.
- `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `nuxt typecheck`, `nuxt build`, `helm lint`, and `helm template` all pass cleanly.

---

## M1 – Core Auth, Authentik Engine & YAML Overlay

**Goal:** Deliver end-to-end authentication, live Authentik catalog resolution, hardened icon proxying, and YAML overlay merging on the backend.

### Work Packages

1. **Dual-Mode Auth (`crates/autoland-auth`):**
   - Implement shared `Principal` model (`uid`, `username`, `email`, `groups`, `is_admin`).
   - **Native OIDC (`goauthentik.io/api`):** Authorization Code + PKCE flow (`/auth/login`, `/auth/callback`), deflate + AES-256-GCM AEAD encryption, automatic multi-cookie chunking (`autoland_session`, `autoland_session.1`, ...), and transparent token refresh using `offline_access` within a configurable skew window.
   - **Trusted Proxy:** Fail-closed peer IP verification (`ConnectInfo<SocketAddr>` against `trustedProxyCidrs`) + constant-time optional shared secret header verification + configurable Authentik headers.
   - **Dev Mode:** Static mock principal & fixture session for local development.
2. **Authentik Client, Access Evaluator & Icon Proxy (`crates/autoland-authentik`):**
   - **OIDC User Mode:** Query `GET /api/v3/core/applications/?only_with_launch_url=true&page_size=100` (with pagination) using the user's OAuth2 access token (`goauthentik.io/api`).
   - **Trusted Proxy Mode:** Service-account token flow resolving user PK (`/api/v3/core/users/?username=`), caching the full app list (`superuser_full_list=true&only_with_launch_url=true`), evaluating `GET /api/v3/core/applications/{slug}/check_access/?for_user=<pk>` with bounded concurrency and per-user TTL cache (`?refresh=true` bypass), and expanding `%(username)s`/`%(email)s` launch URLs.
   - **Hardened Icon Proxy (`/api/v1/icons/{slug}`):** Resolve relative `/media/...` paths, substitute `%(theme)s`, restrict origin, enforce `512 KiB` size limit & image MIME allowlist, cache in memory, and serve `image/svg+xml` with `Content-Security-Policy: default-src 'none'; sandbox` and `X-Content-Type-Options: nosniff`.
3. **YAML Overlay Merger & Hot-Reload (`crates/autoland-config` + `crates/autoland-authentik`):**
   - Filter `hiddenSlugs`, merge `overrides.apps`, apply `groupOrder` and group metadata, and append RBAC-filtered `bookmarks` (`allowedGroups`).
   - Watch `autoland.yaml` (supporting Kubernetes ConfigMap symlink swaps) and atomically swap `ArcSwap<AppConfig>` while preserving previous valid config on parse/validation errors.
4. **Core Server Endpoints (`crates/autoland-server`):**
   - Expose `/auth/{login,callback,logout}`, `/api/v1/me`, `/api/v1/portal`, `/api/v1/icons/{slug}`, `/healthz`, and `/readyz`.

### Acceptance Criteria (Definition of Done)

- Integration tests using mock HTTP servers (`wiremock` / `axum` test servers) verify:
  - OIDC login, chunked AEAD cookie round-trip (>4 KiB payload), transparent refresh, and `goauthentik.io/api` catalog fetch.
  - Trusted-Proxy fail-closed IP/secret enforcement and `check_access?for_user=` filtering.
  - YAML `hiddenSlugs`, `overrides.apps`, `groupOrder`, and RBAC `bookmarks` (`allowedGroups`) merging.
  - Icon proxy size limits, disallowed host rejection, and SVG sandbox headers.
  - Hot-reload swapping valid configs while rejecting malformed YAML without downtime.

---

## M2 – Kronos Portal Frontend (`autoland-web`)

**Goal:** Build the complete, keyboard-first **Kronos** portal UI in Nuxt 4 + TypeScript without a backend database.

### Work Packages

1. **Kronos Topbar + Search-Focus Shell:**
   - Topbar featuring Autoland brand identity, live inline search trigger (`Cmd/Ctrl+K` hint), Grid/Compact density toggle, Refresh button, and User Profile popover (username, email, group badges, Authentik User Settings / Admin links, Sign Out).
   - Auth guard handling `401` responses seamlessly by prompting or redirecting to `/auth/login`.
2. **Application Catalog & Filtering:**
   - Group filter pills ordered by YAML `groupOrder` (plus "All" and "Pinned").
   - Grouped application sections with **Grid** (cards with icon, title, publisher/description, tags, badge, launch arrow) and **Compact** (high-density rows) layouts.
   - Clean loading skeleton states, empty-filter state, and actionable error banner.
3. **Command Palette (`Cmd/Ctrl+K` or `/`):**
   - Fuzzy search across app names, slugs, groups, descriptions, publishers, and tags.
   - Full keyboard navigation (`↑`/`↓`, `Enter` launch, `Cmd/Ctrl+Enter` new tab, `Esc` close) plus quick actions (Refresh Catalog, Toggle Density).
4. **Client-Side Personalization (`localStorage`):**
   - Pin/unpin favorites and track recently launched applications scoped by `principal.uid` so shared browsers keep preferences separated per user.

### Acceptance Criteria (Definition of Done)

- `nuxt typecheck` and `nuxt build` succeed cleanly in strict mode.
- Authenticated users see only their authorized Authentik apps + YAML bookmarks in the Kronos Topbar + Search-Focus UI.
- `Cmd/Ctrl+K` Command Palette, group filters, Grid/Compact toggle, and `uid`-scoped `localStorage` pins/recents work end-to-end against `autoland serve --mode dev` and live Authentik.

---

## M3 – Live Health Checks, Widgets & Observability

**Goal:** Add SSRF-safe server-side health probing with per-user filtered SSE updates, start-page widgets including optional Keto integration, and Prometheus observability.

### Work Packages

1. **SSRF-Guarded Async Health Prober (`crates/autoland-health`):**
   - Dynamic target registry seeded from YAML overrides/bookmarks and live Authentik app fetches with stale-target TTL cleanup.
   - Custom connection-time DNS/IP check blocking loopback, unspecified, and link-local/cloud metadata ranges (plus `blockedCidrs`) against DNS rebinding while permitting configured internal service probing.
   - Bounded async probe worker pool with `followRedirects: false`, configurable `expectedStatuses`, and `degradedThresholdMs` latency classification.
2. **Per-User Status API & SSE Stream (`crates/autoland-server` + `autoland-web`):**
   - Implement `GET /api/v1/status` and SSE `GET /api/v1/status/events` filtering every snapshot and event strictly against the requesting user's authorized targets.
   - Render live status indicators (`up`, `degraded`, `down`, `unknown`) and latency/HTTP-code tooltips on `autoland-web` app cards and Command Palette items with automatic SSE reconnect.
3. **Start-Page Widgets (`autoland-server` + `autoland-web`):**
   - Compact Greeting & Clock header (`12h`/`24h`) and portal health summary.
   - Optional **Keto Workspaces** widget supporting `server-proxy` (forwarding `Principal` via Keto `trusted-proxy` headers + shared secret) and `browser-direct` modes with strict `2s` timeout and silent graceful fallback when disabled or unreachable.
4. **Observability:**
   - Prometheus `/metrics` endpoint exposing HTTP metrics, Authentik API latency/cache ratios, health probe state gauges/histograms, and config reload counters.
   - Optional `ServiceMonitor` template in the Helm chart.

### Acceptance Criteria (Definition of Done)

- Unit and integration tests confirm SSRF protection blocks loopback (`127.0.0.1`, `::1`) and metadata IPs (`169.254.169.254`), ForwardAuth `302`/`401` statuses match properly, and SSE `/api/v1/status/events` never emits statuses for apps unauthorized for User B.
- Keto widget renders active workspaces when Keto is reachable and degrades cleanly (`available: false`, no UI error) when Keto is offline.
- `/metrics` serves valid Prometheus exposition format and `ServiceMonitor` renders cleanly via `helm template`.

---

## M4 – Hardening, Documentation & Release Readiness

**Goal:** Harden security boundaries, finalize operator documentation, and ship automated multi-arch containers and OCI Helm chart releases.

### Work Packages

1. **Security & Helm Hardening:**
   - Enforce `Origin`/`Referer` validation on `POST /auth/logout` and rate limiting on `/api/v1/portal?refresh=true` and `/api/v1/icons/{slug}`.
   - Add strict Helm `NetworkPolicy` (egress restricted to DNS, Authentik, probed targets, and optional Keto), restricted Pod Security Standards (`runAsNonRoot`, `readOnlyRootFilesystem`, dropped capabilities), and complete `deploy/charts/autoland/values.schema.json`.
2. **Operator & Reference Documentation:**
   - Write complete guides: `docs/authentik-oidc-setup.md`, `docs/authentik-proxy-setup.md`, `docs/config-reference.md`, and finalize `docs/local-dev.md`.
3. **Multi-Arch Dockerfiles & Release Pipeline:**
   - Create root `Dockerfile` (distroless non-root Rust binary) and `web/Dockerfile` (`node:24-alpine` non-root Nuxt server).
   - Add `.github/workflows/release.yml` building `linux/amd64` + `linux/arm64` images to GHCR (`ghcr.io/<owner>/autoland`, `ghcr.io/<owner>/autoland-web`) and publishing the Helm chart (`deploy/charts/autoland/`) as an OCI artifact on tag push.

### Acceptance Criteria (Definition of Done)

- Helm chart passes `helm lint` and `helm template` across OIDC, Trusted Proxy, Ingress, Gateway API, `NetworkPolicy`, and `ServiceMonitor` value combinations, validated against `values.schema.json`.
- Both container images build reproducibly for multi-arch and run cleanly under Kubernetes `restricted` Pod Security Standards with read-only root filesystems.
- Release workflow packages and verifies both container images and the OCI Helm chart cleanly.
