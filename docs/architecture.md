# Autoland – Technical Architecture

This document specifies the technical system architecture of **Autoland**, its **Rust** + **Nuxt 4** component design, dual-mode **Authentik** integration (`goauthentik.io/api` OIDC and `trusted-proxy`), declarative YAML overlay engine, SSRF-safe health prober, and Kubernetes deployment model.

---

## 1. System Overview

```mermaid
flowchart TB
    Browser["Browser (User)"]
    Edge["Ingress / Gateway API / Optional Authentik Outpost"]

    subgraph K8s["Namespace: autoland-system (or Docker Compose)"]
        Web["autoland-web (Nuxt 4 + TS / Kronos)"]
        Server["autoland-server (Rust / Axum REST + SSE)"]
        Prober["autoland-health (SSRF-Safe Background Prober)"]
        Config["autoland.yaml (ConfigMap / Hot-Reload)"]
    end

    Authentik["Authentik v3 API (/api/v3/core/applications/)"]
    Services["Cluster / Homelab Services (HTTP/HTTPS Probes)"]
    Keto["Optional: Keto Workspaces API"]

    Browser --> Edge
    Edge -->|"UI"| Web
    Edge -->|"Auth / API / SSE"| Server

    Web -->|"Proxied /api/v1 & /auth"| Server
    Config -.->|"Atomic Watch / Reload"| Server
    Server <-->|"Target Registry & Filtered Status SSE"| Prober

    Server -->|"User OIDC Token or Service Token"| Authentik
    Prober -->|"Bounded HTTP/HTTPS Health Probes"| Services
    Server -.->|"Optional Session Widget (Trusted-Proxy)"| Keto
```

### Design Overview

- **Zero External State:** Both `autoland-server` and `autoland-web` run completely statelessly without any database or cache cluster (no PostgreSQL, SQLite, or Redis).
- **Single Source of Truth:** User access control is enforced by Authentik and verified on every session; YAML overlays come from a declarative ConfigMap (`autoland.yaml`).
- **Clean Separation:** `autoland-web` renders the Kronos Nuxt 4 UI and proxies `/auth` and `/api/v1` to `autoland-server` over internal HTTP; `autoland-server` handles all security boundaries, Authentik API communication, icon proxying, health probing, and optional Keto integration.

---

## 2. Components & Binary Design

All Rust backend logic resides in a single Cargo workspace (`crates/`) and compiles into **one unified binary (`autoland`)** (`autoland serve | validate-config | schema`), paired with the `autoland-web` frontend container.

| Component | Role | Responsibilities |
|---|---|---|
| **`autoland-config`** | Typed Configuration & Schema | Defines `AppConfig` structs (`serde` + `schemars`), parses `autoland.yaml`, merges environment secret overrides, validates semantic constraints, exports JSON Schema (`autoland schema`), and manages atomic hot-reload via `ArcSwap`. |
| **`autoland-auth`** | Dual-Mode Authentication | Implements shared `Principal` model, **Mode A** Native OIDC (PKCE + `goauthentik.io/api` + compressed/chunked AEAD cookies + transparent token refresh), **Mode B** fail-closed `trusted-proxy` header verification, and **Mode C** `dev` mock auth. |
| **`autoland-authentik`** | Authentik v3 Client & Icon Proxy | Queries `/api/v3/core/applications/` in user-token or service-token (`check_access`) mode, applies YAML overrides & group filtering, expands URL templates, and serves cached, SVG-sandboxed icons via `/api/v1/icons/{slug}`. |
| **`autoland-health`** | SSRF-Safe Background Prober | Maintains a deduplicated registry of probe targets (derived from Authentik apps + YAML overrides/bookmarks), performs async HTTP/HTTPS checks with connection-time IP filtering, and broadcasts updates over a tokio channel. |
| **`autoland-server`** | Axum Control-Plane API & SSE | Serves `/auth/*`, `/api/v1/{me,portal,icons,status,status/events,widgets/keto}`, `/healthz`, `/readyz`, and Prometheus `/metrics`; filters health updates strictly per authenticated user. |
| **`autoland-cli`** | Unified Binary Entrypoint | CLI wrapper (`clap`) exposing `autoland serve`, `autoland validate-config`, and `autoland schema` with structured `tracing` JSON/pretty logging. |
| **`autoland-web`** | Nuxt 4 + TS Frontend (`Kronos`) | Topbar + Search-Focus portal UI (`@nuxt/ui` v4, Tailwind CSS v4), Command Palette (`Cmd/Ctrl+K`), `localStorage` pins/recents, live SSE status badges, and optional Keto widget. |

---

## 3. Authentication & Authentik API Architecture

All authentication modes produce the same `Principal` (`uid`, `username`, `email`, `groups`, `is_admin`) plus an optional `AuthentikSessionContext` carrying the user's OAuth2 tokens when running in OIDC mode.

### 3.1 Mode A – Native OIDC with `goauthentik.io/api` (Primary)

This is the recommended mode because Autoland requires **no static Authentik API token** and delegates policy evaluation natively to Authentik.

1. **Authorization Code Flow + PKCE:**
   - Redirects unauthenticated users to Authentik requesting scopes: `openid profile email groups goauthentik.io/api` (plus `offline_access` for refresh tokens).
   - Stores short-lived PKCE verifier, `state`, `nonce`, and sanitized relative `return_to` inside an encrypted `HttpOnly` transaction cookie (`autoland_oidc_tx`).
2. **Stateless Compressed & Chunked AEAD Cookies:**
   - Authentik JWT access tokens + refresh tokens + claims frequently exceed the ~4 KiB browser cookie size limit.
   - To remain 100% stateless (no Redis) and multi-replica compatible, `autoland-auth` serializes the session payload as JSON, compresses it with **Deflate** (`flate2`), encrypts it with **AES-256-GCM** using a key derived from `AUTOLAND_SESSION_SECRET`, and splits the base64url ciphertext across `HttpOnly; Secure; SameSite=Lax` cookies (`autoland_session`, `autoland_session.1`, ...) whenever a chunk exceeds 3800 bytes.
3. **Transparent Token Refresh:**
   - When a request arrives within the expiry skew window (default `60s` before `expires_at`) and a refresh token is present, `autoland-auth` refreshes the token pair against Authentik's token endpoint and writes updated `Set-Cookie` headers onto the response.
   - If refresh fails (e.g., user revoked session or token expired), the session cookie is cleared and the API responds with `401 Unauthorized`.
4. **Catalog Fetch in User Context:**
   - Calls `GET /api/v3/core/applications/?only_with_launch_url=true&page_size=100` (following pagination if `next` is present) with `Authorization: Bearer <user_access_token>`.
   - Authentik automatically filters applications according to the user's bound policies and substitutes placeholders such as `%(username)s` in `launch_url`.

### 3.2 Mode B – Trusted Proxy / Authentik Proxy Outpost (Optional)

Designed for setups where an Authentik Proxy Outpost sits in front of Autoland via Ingress/Gateway ForwardAuth.

1. **Fail-Closed Header Verification:**
   - Identical zero-trust guarantees to `keto-auth`: `autoland-auth` checks **both** the raw TCP peer IP (`ConnectInfo<SocketAddr>`) against `auth.trustedProxy.trustedCidrs` and an optional constant-time shared secret header (`sharedSecretHeader` / `AUTOLAND_PROXY_SHARED_SECRET`).
   - Empty `trustedCidrs` or missing `ConnectInfo` always fails closed with `401 Unauthorized`.
2. **Catalog & Access Evaluation via Read-Only Service Token:**
   - Because Authentik's `GET /api/v3/core/applications/` endpoint does not provide a `for_user` query parameter on the list viewset, `autoland-authentik` uses a read-only Authentik Service Account token (`AUTOLAND_AUTHENTIK_API_TOKEN`) in a 4-step pipeline:
     1. Resolve the signed-in user's integer primary key via `GET /api/v3/core/users/?username=<username>` (in-memory cached for 5 minutes).
     2. Fetch the full application list via `GET /api/v3/core/applications/?superuser_full_list=true&only_with_launch_url=true&page_size=100` (cached for 60 seconds).
     3. Evaluate per-application access via `GET /api/v3/core/applications/{slug}/check_access/?for_user=<pk>` using bounded concurrency (default `10` in-flight requests) and a short per-user TTL cache (default `30s`, explicitly bypassable with `GET /api/v1/portal?refresh=true`).
     4. Expand `%(username)s` and `%(email)s` placeholders in launch URLs safely for the authenticated user.

### 3.3 Mode C – Local Dev Mode (`dev`)

- Provides a static mock `Principal` (`uid`, `username`, `groups`) and fixture applications/bookmarks so UI and integration work run cleanly offline without Authentik.

### 3.4 Hardened Icon Proxy (`/api/v1/icons/{slug}`)

Authentik stores icons under `/media/...` on its internal origin or as external URLs containing `%(theme)s`. Routing browser image fetches directly to Authentik can break behind internal URLs or expose private topologies.

- **URL Resolution & Theme Substitution:** Resolves relative icon paths against `authentik.internalUrl` (falling back to `authentik.publicUrl`) and replaces `%(theme)s` with `dark` or `light` (validated `?theme=dark|light` query parameter).
- **Origin & Size Guardrails:** By default fetches only from the configured Authentik origin (with optional explicit `allowedHosts` opt-in for external icon CDNs), disables redirects onto untrusted origins, enforces a `512 KiB` body limit, and validates image MIME types (`image/png`, `image/jpeg`, `image/webp`, `image/svg+xml`, `image/x-icon`, `image/avif`).
- **LRU/TTL Cache & SVG Sandbox:** Caches fetched icon bytes in a bounded in-memory cache (`maxEntries` + TTL). Every response sets `X-Content-Type-Options: nosniff` and `Cache-Control: private, max-age=300`, and responses with `image/svg+xml` strictly set `Content-Security-Policy: default-src 'none'; sandbox` to neutralize embedded scripts.

---

## 4. Declarative YAML Configuration (`autoland.yaml`)

All Autoland configuration lives in a single YAML file (`autoland.yaml`), validated against a generated JSON Schema and reloadable without restarts.

### 4.1 Annotated Example Configuration

```yaml
portal:
  title: "Autoland"
  subtitle: "Homelab Platform Portal"
  defaultDensity: "grid" # grid | compact
  openLinksInNewTabDefault: true
  authentikUserSettingsUrl: "https://auth.example.com/if/user/#/settings"
  authentikAdminUrl: "https://auth.example.com/if/admin/"

auth:
  mode: "oidc" # oidc | trusted-proxy | dev
  adminGroups:
    - "admins"
    - "autoland-admins"
  sessionCookieName: "autoland_session"
  sessionTtlSecs: 28800
  cookieSecure: true
  cookieDomain: ""
  oidc:
    issuerUrl: "https://auth.example.com/application/o/autoland/"
    clientId: "autoland-portal"
    redirectUrl: "https://autoland.example.com/auth/callback"
    scopes:
      - "openid"
      - "profile"
      - "email"
      - "groups"
      - "goauthentik.io/api"
      - "offline_access"
    groupsClaim: "groups"
    postLoginRedirect: "/"
  trustedProxy:
    trustedCidrs:
      - "10.0.0.0/8"
      - "172.16.0.0/12"
      - "192.168.0.0/16"
    sharedSecretHeader: "X-Autoland-Outpost-Secret"
    usernameHeader: "X-authentik-username"
    uidHeader: "X-authentik-uid"
    emailHeader: "X-authentik-email"
    groupsHeader: "X-authentik-groups"
    groupsSeparator: "|"

authentik:
  internalUrl: "http://authentik-server.authentik.svc.cluster.local:9000"
  publicUrl: "https://auth.example.com"
  requestTimeoutMs: 5000
  catalogCacheTtlSecs: 60
  userAccessCacheTtlSecs: 30
  checkAccessConcurrency: 10
  iconProxy:
    enabled: true
    allowExternalHosts: false
    maxSizeBytes: 524288
    cacheTtlSecs: 600
    maxCacheEntries: 256

overrides:
  hiddenSlugs:
    - "autoland"
    - "authentik-outpost"
  groupOrder:
    - "Platform"
    - "Productivity"
    - "Media"
    - "Infrastructure"
  groups:
    Platform:
      icon: "i-lucide-cpu"
    Media:
      icon: "i-lucide-film"
  apps:
    keto:
      group: "Platform"
      sortOrder: 10
      tags: ["workspaces", "desktop", "selkies"]
      badge: "Core"
      probeUrl: "http://keto-server.keto-system.svc.cluster.local:8080/healthz"
      probeExpectedStatus: [200]
    immich:
      group: "Media"
      tags: ["photos", "backup"]
      probeUrl: "http://immich-server.media.svc.cluster.local:2283/api/server/ping"

bookmarks:
  - id: "proxmox-main"
    name: "Proxmox VE"
    group: "Infrastructure"
    url: "https://pve.internal.example.com"
    icon: "i-lucide-server"
    description: "Cluster hypervisor management"
    tags: ["hypervisor", "infra"]
    badge: "Infra"
    openInNewTab: true
    allowedGroups: ["admins", "infra-ops"]
    probeUrl: "https://pve.internal.example.com/api2/json/version"
    probeExpectedStatus: [200, 401]

health:
  enabled: true
  intervalSecs: 30
  timeoutMs: 2500
  concurrency: 12
  degradedThresholdMs: 1200
  followRedirects: false
  expectedStatuses: [200, 204, 301, 302, 303, 307, 308, 401]
  allowTlsInsecure: false
  ssrf:
    blockLoopback: true
    blockLinkLocal: true
    blockedCidrs:
      - "169.254.169.254/32"
      - "100.100.100.200/32"
      - "fe80::/10"

widgets:
  greeting:
    enabled: true
    clockFormat: "24h" # 12h | 24h
    showStatsSummary: true
  keto:
    enabled: true
    mode: "server-proxy" # server-proxy | browser-direct
    baseUrl: "http://keto-server.keto-system.svc.cluster.local:8080"
    publicUrl: "https://keto.example.com"
    timeoutMs: 2000
    trustedProxyHeaderSecretName: "X-Keto-Outpost-Secret"
```

### 4.2 Secrets, Hot-Reload & Schema Validation

- **Secret Injection:** Sensitive credentials are never required inside `autoland.yaml` and are loaded from environment variables (or Kubernetes Secrets via `existingSecret`):
  - `AUTOLAND_SESSION_SECRET` (required in `oidc` mode, minimum 32 bytes recommended)
  - `AUTOLAND_OIDC_CLIENT_SECRET` (optional for public PKCE clients, required for confidential clients)
  - `AUTOLAND_AUTHENTIK_API_TOKEN` (required in `trusted-proxy` mode)
  - `AUTOLAND_PROXY_SHARED_SECRET` (optional shared secret header for `trusted-proxy` mode)
  - `AUTOLAND_KETO_PROXY_SECRET` (optional shared secret header for Keto `server-proxy` bridge)
- **Atomic Hot-Reload:** `autoland-server` watches the configuration file path (handling Kubernetes ConfigMap symlink swaps via parent directory watching and debounced reloads). Valid updates atomically swap the live `ArcSwap<AppConfig>`; invalid YAML updates log a structured error, increment a Prometheus failure metric, and keep the previous valid config active.
- **Schema Generation & Validation:** Running `autoland schema` deterministically outputs the JSON Schema for IDE autocomplete and CI drift detection; `autoland validate-config --file autoland.yaml` verifies syntax and semantic constraints offline.

---

## 5. Server-Side Health Prober & SSRF Protection (`autoland-health`)

### 5.1 Dynamic Target Registry

- Whenever `autoland-authentik` fetches an application list for a user, it registers probe targets `(target_id, probe_url, expected_statuses, probe_disabled)` into `autoland-health`'s shared registry (deduplicated by `target_id` and refreshed with a configurable stale-target TTL, e.g., 15 minutes).
- Static YAML `bookmarks` and `overrides.apps` targets are loaded directly from `AppConfig` on startup and config reload.
- Apps with `probeDisabled: true` are marked `disabled` and skipped by the prober.

### 5.2 Connection-Time SSRF Defense

- Health targets originate exclusively from Authentik application URLs and operator-controlled `autoland.yaml`—never from unvalidated client query parameters.
- Before establishing any outbound TCP connection, `autoland-health` performs DNS resolution and validates every resolved IP address inside a custom connector/resolver (`reqwest` DNS override) to prevent **DNS rebinding** and redirects to blocked destinations:
  - Always blocks loopback (`127.0.0.0/8`, `::1`), unspecified (`0.0.0.0/8`, `::`), and link-local / cloud metadata ranges (`169.254.0.0/16`, `fe80::/10`) by default.
  - Blocks any additional CIDRs listed in `health.ssrf.blockedCidrs`.
  - Allows private RFC1918 / Kubernetes cluster CIDRs (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`) so operators can probe internal services via `probeUrl` without fighting cloud-only defaults (unless explicitly restricted via `blockedCidrs`).

### 5.3 ForwardAuth-Compatible Probing & Per-User SSE Filtering

- Because many homelab web apps sit behind Authentik Proxy Outpost ForwardAuth, unauthenticated HTTP probes often receive `302 Found` (redirect to login) or `401 Unauthorized`. Autoland handles this cleanly via `followRedirects: false` (default) and configurable `expectedStatuses`, or by setting an internal service `probeUrl`.
- Probe state transitions (`up`, `degraded` when latency exceeds `degradedThresholdMs`, `down`, `unknown`) are broadcast internally.
- **Strict Authorization Filtering:** Both `GET /api/v1/status` and SSE `GET /api/v1/status/events` compute the requesting user's authorized target IDs from their Authentik catalog and matching YAML bookmarks, filtering emitted status snapshots and SSE events so a user never observes the existence or state of an unauthorized service.

---

## 6. Optional Keto Workspaces Integration

Autoland can optionally display active user sessions from [`Aelytud/Keto-Workspace`](https://github.com/Aelytud/Keto-Workspace) in a compact start-page widget.

1. **`server-proxy` Mode (Recommended in Kubernetes):**
   - `autoland-server` requests the user's active workspaces from `keto-server` over internal cluster DNS (`http://keto-server.keto-system.svc.cluster.local:8080/api/v1/workspaces`).
   - `autoland-server` forwards the authenticated user's `Principal` using Keto's `trusted-proxy` headers (`X-authentik-username`, `X-authentik-uid`, `X-authentik-groups`, `X-authentik-email`) along with the configured shared secret (`X-Keto-Outpost-Secret` from `AUTOLAND_KETO_PROXY_SECRET`), and the `autoland-server` pod CIDR is added to Keto's `auth.trustedProxy.trustedCidrs`.
   - This works cleanly even when Autoland uses Native OIDC (`goauthentik.io/api`) while Keto runs behind `trusted-proxy`.
2. **`browser-direct` Mode:**
   - `autoland-web` calls Keto's public API directly from the browser (`credentials: 'include'`) when both apps share an SSO outpost cookie domain and Keto's `server.corsOrigins` includes Autoland's origin.
3. **Graceful Degradation:**
   - Calls enforce a strict timeout (default `2000ms`). If Keto is disabled, unconfigured, or unreachable, `/api/v1/widgets/keto` returns `{ "enabled": true, "available": false, "workspaces": [] }` with HTTP `200` so the portal never stalls or displays blocking errors.

---

## 7. HTTP API Contract (`/auth` & `/api/v1`)

| Method | Path | Auth | Purpose |
|---|---|---|---|
| `GET` | `/auth/login` | Public | Initiates OIDC Authorization Code + PKCE flow against Authentik (redirects immediately in `trusted-proxy` / `dev` mode). |
| `GET` | `/auth/callback` | Public | Exchanges authorization code, validates ID token & `nonce`, seals compressed/chunked AEAD session cookie, and redirects to `return_to`. |
| `POST` | `/auth/logout` | Session | Validates `Origin`/`Referer` against portal origin, clears session cookies, and returns Authentik end-session redirect target if configured. |
| `GET` | `/api/v1/me` | Required | Returns authenticated `Principal` (`uid`, `username`, `email`, `groups`, `isAdmin`), `authMode`, portal display metadata, and widget config flags. |
| `GET` | `/api/v1/portal` | Required | Fetches live authorized Authentik apps (optional `?refresh=true`), merges YAML overrides and RBAC-filtered bookmarks, applies group ordering, and returns current health snapshot. |
| `GET` | `/api/v1/icons/{slug}` | Required | Serves proxied, cached, and MIME/CSP-hardened application icons (supports `?theme=dark\|light`). |
| `GET` | `/api/v1/status` | Required | Returns current health status map filtered strictly to the user's authorized apps and bookmarks. |
| `GET` | `/api/v1/status/events` | Required | SSE stream emitting real-time health status changes filtered strictly to the user's authorized targets, with periodic keepalive comments. |
| `GET` | `/api/v1/widgets/keto` | Required | Optional bridge returning active Keto workspaces for the authenticated user (or `available: false` on timeout/failure). |
| `GET` | `/healthz` | Public | Lightweight liveness probe for Kubernetes. |
| `GET` | `/readyz` | Public | Readiness probe verifying valid loaded config (and optional Authentik discovery reachability in OIDC mode). |
| `GET` | `/metrics` | Internal | Prometheus metrics endpoint (HTTP latency, Authentik API calls/cache hits, health probe statuses, config reload status). |

---

## 8. Deployment, Security Hardening & Repository Layout

### Distribution & Container Hardening

- **Container Images:** Multi-arch (`linux/amd64`, `linux/arm64`) images published to GHCR:
  - `ghcr.io/aelytud/autoland`: `rust` builder -> `gcr.io/distroless/cc-debian12:nonroot` (`USER 65532:65532`)
  - `ghcr.io/aelytud/autoland-web`: `node:24-alpine` builder -> `node:24-alpine` non-root runner (`USER node`, port `3000`)
- **Helm Chart (`deploy/charts/autoland/`):**
  - Renders `ConfigMap` (`autoland.yaml`), `Secret` / `existingSecret`, `Deployments` (`server`, `web`), `Services`, optional `Ingress` or Gateway API `HTTPRoute`, restricted `NetworkPolicy` (permitting `autoland-server` egress only to DNS, Authentik, probed targets, and optional Keto), Pod Security Standards (`restricted` — `runAsNonRoot: true`, `readOnlyRootFilesystem: true`, `allowPrivilegeEscalation: false`, `capabilities.drop: ["ALL"]`), and optional Prometheus `ServiceMonitor`.
  - Validated via `values.schema.json` and `helm lint` / `helm template` in CI, published as an OCI chart to `oci://ghcr.io/<owner>/charts`.

### Planned Directory Tree

```text
Autoland/
├── Cargo.toml                        # Rust workspace definition
├── Cargo.lock
├── Dockerfile                        # Multi-stage distroless backend image
├── crates/
│   ├── autoland-config/                   # AppConfig structs, JSON Schema, validation & ArcSwap hot-reload
│   ├── autoland-auth/                     # Native OIDC (goauthentik.io/api + chunked AEAD cookies), Trusted Proxy & Dev
│   ├── autoland-authentik/                # Authentik v3 client, check_access evaluator, YAML merger & icon proxy
│   ├── autoland-health/                   # SSRF-guarded async HTTP/HTTPS prober & target registry
│   ├── autoland-server/                   # Axum API (/api/v1, /auth/*), per-user SSE, Keto bridge & /metrics
│   └── autoland-cli/                      # Unified CLI (serve | validate-config | schema)
├── web/                              # Nuxt 4 + TypeScript frontend (Kronos Topbar + Search-Focus)
│   ├── Dockerfile
│   ├── nuxt.config.ts
│   └── app/
├── deploy/
│   └── charts/autoland/                   # Official Helm chart (ConfigMap, Deployments, NetPol, Ingress/Gateway, ServiceMonitor)
├── examples/                         # Example autoland.yaml configurations (oidc, trusted-proxy, dev)
├── .github/workflows/                # ci.yml & release.yml
└── docs/
    ├── concept.md                    # Product & domain concept
    ├── architecture.md               # Technical architecture
    └── plan.md                       # Implementation plan (M0–M4)
```
