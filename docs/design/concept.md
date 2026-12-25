# Autoland – Product & Domain Concept

## 1. Vision & Scope

**Autoland** is a standalone, zero-database homelab and platform application portal built to replace dashboards such as Homarr or Heimdall with an uncompromising, unified **Kronos** UI and a clean GitOps-first deployment model.

Instead of duplicating user directories, permissions, and service definitions inside a separate database, Autoland connects directly to **Authentik** as its single source of truth. Every user signs in via Authentik and immediately sees only the applications they are authorized to access—augmented with lightweight declarative YAML overlays, real-time server-side health indicators, keyboard-first navigation, and optional integration with [`Aelytud/Keto-Workspace`](https://github.com/Aelytud/Keto-Workspace) workspaces.

As the first user-facing platform app in the homelab suite, Autoland establishes the design language, CI/CD release conventions, and Helm packaging patterns reused across subsequent services.

### Scope Boundaries (What Autoland Intentionally Excludes)

To stay fast, secure, and effortless to operate, Autoland explicitly draws boundaries around the following areas:

- **No database & no admin CMS:** Autoland has no PostgreSQL or SQLite. Every person arranges their own start page in the browser (widgets, background, sections), and the server keeps it as a small file. Authentik owns application definitions and access policies; GitOps YAML (`autoland.yaml`) owns portal overrides and extra bookmarks; browser `localStorage` owns recent launches.
- **No bloated third-party service widget ecosystem:** Autoland does not embed `*arr` media queues, torrent dashboards, Docker socket integrations, or custom API scrapers for dozens of third-party apps. Health status relies strictly on clean HTTP/HTTPS probing. Widgets with service data exist for the Kronos apps only (Halcyon, Homemanager, Keto, Acheron); everything else can be linked or embedded.
- **No reverse-proxy or SSO-gateway role:** Autoland does not terminate traffic for downstream applications or act as an auth outpost. Applications keep their own Ingress/Gateway routes and Authentik policies.

---

## 2. Core Principles

1. **Zero Database (Authentik Single Source of Truth):**
   All primary application entries, launch URLs, icons, descriptions, publishers, and policy evaluations originate live from Authentik's v3 API. Nothing needs to be synced into a secondary database or backed up separately.
2. **Stateless & Multi-Replica Ready:**
   Session state (including OIDC tokens) is compressed, authenticated-encrypted (AES-256-GCM AEAD), and chunked safely into `HttpOnly` browser cookies. Multiple `autoland-server` replicas scale horizontally without Redis or sticky sessions.
3. **Dual-Mode Zero-Trust Authentication:**
   Native OIDC with Authentik's `goauthentik.io/api` scope is the primary mode—allowing Autoland to query `/api/v3/core/applications/` directly in the user's own security context without any privileged service-account token. For clusters routing traffic behind an Authentik Proxy Outpost, Autoland also supports fail-closed `trusted-proxy` header verification paired with a read-only service-account token.
4. **Declarative YAML Overlays & GitOps:**
   All customizations (hidden internal slugs, group ordering, custom tags/badges, internal probe URLs, and RBAC-scoped bookmarks) are defined in typed YAML (`autoland.yaml`), validated against a generated JSON Schema, and hot-reloaded without restarting pods.
5. **Unified `Kronos` Design System (Topbar + Search-Focus):**
   The frontend uses Nuxt 4, TypeScript, `@nuxt/ui` v4, and the `Aelytud/Kronos` visual palette in a distraction-free **Topbar + Search-Focus** shell designed for instant app launching rather than dense administrative navigation.

---

## 3. Complete Feature Set

### 3.1 Authentik Live Application Catalog

- Queries `GET /api/v3/core/applications/?only_with_launch_url=true` on Authentik so internal/non-launchable entries (such as backend-only providers) are cleanly filtered out.
- Renders each application's `name`, `slug`, `group`, `launch_url`, `open_in_new_tab`, `meta_description`, `meta_publisher`, and `meta_icon`.
- Proxies and caches `meta_icon` server-side via `/api/v1/icons/{slug}`, resolving Authentik relative `/media/...` paths and `%(theme)s` placeholders (`dark`/`light`) safely behind cluster boundaries.
- Provides a manual **Refresh** action to bypass short-lived catalog caches immediately after Authentik policy or application changes.

### 3.2 Search, Command Palette (`Cmd/Ctrl+K`) & Client-Side Personalization

- **Instant Fuzzy Search:** Client-side search across application names, slugs, groups, descriptions, publishers, and YAML tags.
- **Command Palette (`Cmd/Ctrl+K` or `/`):** Keyboard-first launcher supporting arrow navigation (`↑`/`↓`), `Enter` to open, `Cmd/Ctrl+Enter` to open in a new tab, and quick actions (refresh catalog, toggle density, switch theme/settings).
- **Group Filtering & Density Toggle:** Quick category filter pills derived from Authentik groups + YAML `groupOrder`, and a switch between **Grid** (rich cards) and **Compact** (high-density list) layouts.
- **Client-Side Favorites & Recents:** Users can pin favorite applications and view recently launched apps. Favorites belong to the start page kept by the server; recent launches stay in the browser.

### 3.3 Declarative YAML Overrides & RBAC Bookmarks

- **Slug Filtering (`hiddenSlugs`):** Hide internal or redundant Authentik entries such as Autoland itself (`autoland`), proxy outpost helpers, or service-only providers.
- **Group Ordering & Metadata:** Define `groupOrder` and optional display icons/titles per Authentik group name so important sections appear first.
- **Per-Application Overrides:** Enrich or adjust any Authentik slug with custom `sortOrder`, `group` override, `icon`, `description`, `tags`, `badge` (e.g. `Prod`, `Beta`, `GPU`), `openInNewTab`, `probeUrl`, `probeExpectedStatus`, or `probeDisabled`.
- **RBAC-Scoped Static Bookmarks:** Add direct links for infrastructure or devices outside Authentik (e.g., hypervisors, switches, routers, status pages, external docs) with optional `allowedGroups` matched against the authenticated user's Authentik groups.

### 3.4 Server-Side Live Health Checks

- Background HTTP/HTTPS probing of registered application and bookmark endpoints at a configurable interval (default `30s`).
- Visual status indicators on cards (`up`, `degraded`, `down`, `unknown`) with tooltips displaying HTTP status code, latency (`ms`), and last check timestamp, updated live via **Server-Sent Events (SSE)**.
- **ForwardAuth-Friendly Probing:** Defaults to `followRedirects: false` and allows per-app `probeExpectedStatus` (e.g. accepting `302` or `401` redirects to Authentik) or an internal cluster `probeUrl` (e.g. `http://immich-server.media.svc.cluster.local:2283/api/server/ping`) to test the real service rather than the login wall.
- **Zero Information Leakage & SSRF Safety:** Connection-time IP verification blocks loopback and cloud metadata endpoints, while `/api/v1/status` and SSE streams strictly filter status events to only the applications the requesting user is authorized to view.

### 3.5 Personal Start Page

Every person has their own widget grid, background, header, sections and app order. See
[configuration.md](../configuration.md) for what each widget needs. The points below are the original plan.

- **Greeting & Clock Header:** Compact, time-aware greeting (`Good morning, <user>`) with configurable `12h`/`24h` clock and date display integrated cleanly above the search/catalog area.
- **Portal Summary:** Optional compact counter showing accessible apps and healthy/degraded counts.
- **Optional Keto Workspaces Widget:** Displays the user's active [`Aelytud/Keto-Workspace`](https://github.com/Aelytud/Keto-Workspace) sessions (workspace name, template, status phase, idle countdown) with a one-click **Open Stream** button and quick launch link to Keto. Gracefully hides itself when disabled or when Keto is unreachable.

### 3.6 Dual-Mode Authentication & User Profile

- **Primary – Native OIDC (`goauthentik.io/api`):** Authorization Code Flow + PKCE requesting `openid profile email groups goauthentik.io/api` (+ `offline_access`). Automatic silent refresh via encrypted cookies when the access token approaches expiry.
- **Optional – Trusted Proxy (Authentik Outpost):** Fail-closed verification of `ConnectInfo` source IP against `trustedProxyCidrs` and optional shared secret header, paired with a read-only Authentik service token to evaluate `check_access?for_user=<pk>`.
- **Local Dev Mode (`dev`):** Mock user and fixture applications/bookmarks for offline UI and backend development without a live cluster or Authentik instance.
- **User Profile Menu:** Displays username, email, and Authentik groups, plus configurable shortcuts to Authentik User Settings, Authentik Admin (when admin), and **Sign Out**.

### 3.7 Observability & GitOps Operations

- Prometheus `/metrics` endpoint exposing HTTP request durations, Authentik API latency/cache hits, active SSE clients, and per-target health check states.
- Readiness and liveness probes (`/healthz`, `/readyz`), structured JSON logs (`tracing`), and CLI validation tools (`autoland validate-config`, `autoland schema`).

---

## 4. Tech Stack & Kronos Integration

| Layer | Choice | Rationale |
|---|---|---|
| **Backend & API** | **Rust** (`axum`, `reqwest`, `tokio`, `tower`, `schemars`) | Low memory footprint, memory-safe crypto/cookie handling, reliable async SSE & health probing, and strict config schema validation. |
| **Frontend** | **Nuxt 4 + TypeScript** (`web/`) | Fast SPA/hybrid rendering using `@nuxt/ui` v4, Tailwind CSS v4, and the design language of [`Aelytud/Kronos`](https://github.com/Aelytud/KronosUI). |
| **Design Language** | **Kronos (`#09090b` / `zinc` / `emerald`)** | Shares exact surface tokens (`#09090b`, `#121216`, `#18181f`), subtle `rgba(255,255,255,0.08)` borders, and `emerald` accent with Keto, adapted into a streamlined **Topbar + Search-Focus** shell for rapid portal access. |
| **Configuration & Deployment** | **YAML** (`autoland.yaml` + Helm Chart) | Native Kubernetes ConfigMap hot-reloading, schema validation in CI, and reproducible OCI Helm releases for Flux/ArgoCD. |

---

## 5. Implementation Milestones

| Milestone | Focus | Key Deliverables |
|---|---|---|
| **M0 – Foundation & Repo Setup** | Structure & Tooling | Rust Cargo workspace (6 crates), `autoland-config` typed YAML + JSON Schema generator (`autoland schema`, `autoland validate-config`), Nuxt 4 + `@nuxt/ui` v4 Kronos skeleton, Helm chart skeleton (`deploy/charts/autoland/`), example `autoland.yaml` configs, local dev guide, and CI pipeline. |
| **M1 – Core Auth, Authentik Engine & YAML Overlay** | Auth, API & Caching | `autoland-auth` (Native OIDC `goauthentik.io/api` + compressed/chunked AEAD cookies + refresh, fail-closed `trusted-proxy`, `dev` mode), `autoland-authentik` (paginated user catalog + `check_access` evaluator + hardened icon proxy), YAML overlay merger with hot-reload, and `/api/v1/{me,portal,icons}` endpoints. |
| **M2 – Kronos Portal Frontend (`autoland-web`)** | End-to-End Portal UX | Kronos Topbar + Search-Focus layout, Grid/Compact cards, Authentik group filter pills, `Cmd/Ctrl+K` Command Palette, user-scoped `localStorage` Favorites & Recents, User Profile popover, and clean loading/empty/error handling. |
| **M3 – Live Health Checks, Widgets & Observability** | Probing, Keto & Metrics | `autoland-health` connection-time SSRF-guarded async prober, ForwardAuth-aware status rules, per-user filtered `/api/v1/status` + SSE `/api/v1/status/events`, UI status badges & tooltips, Greeting/Clock & optional Keto Workspaces widget (`server-proxy` / `browser-direct`), Prometheus `/metrics` & `ServiceMonitor`. |
| **M4 – Hardening, Documentation & Release Readiness** | Security & Delivery | Origin/CSRF checks on `POST /auth/logout`, rate limiting on refresh/icon proxy, Kubernetes `NetworkPolicy` & restricted PSS, Helm `values.schema.json`, full Authentik OIDC/Outpost & config reference docs, multi-arch Dockerfiles, and GHCR + OCI Helm release workflow. |
