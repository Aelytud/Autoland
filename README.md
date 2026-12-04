# Autoland

**Autoland** is a lightweight, zero-database, Kubernetes-native application portal powered directly by the **Authentik Applications API**—built with **Rust**, **Nuxt 4**, and declarative **YAML** configuration in the **Kronos** design system.

Autoland establishes the foundational UI design conventions and GitOps deployment workflow for the homelab platform alongside [`Aelytud/Keto-Workspace`](https://github.com/Aelytud/Keto-Workspace), replacing heavy, database-backed dashboards like Homarr or Heimdall with a fast, strictly authorized, zero-maintenance portal.

---

## Core Principles

- **Zero Database (Authentik as Single Source of Truth):** Autoland stores no persistent state of its own. Applications, launch URLs, icons, descriptions, and user access policies are fetched live from the Authentik Applications API.
- **Stateless & Dual-Mode Zero-Trust Auth:** Primary authentication uses **Native OIDC** with Authentik's `goauthentik.io/api` scope—querying only what the signed-in user is permitted to see without requiring a static superuser token. Session state lives in compressed, AES-256-GCM encrypted, automatically chunked `HttpOnly` cookies (multi-replica ready without Redis). Optional **Trusted Proxy** mode supports Authentik Proxy Outposts with fail-closed peer CIDR verification and a read-only service token.
- **Declarative YAML & GitOps Overlays:** Portal branding, hidden slugs, explicit group ordering, custom tags/badges, internal health-probe URLs, and RBAC-scoped extra bookmarks live in a single validated `autoland.yaml` file (`ConfigMap`-friendly with atomic hot-reload).
- **SSRF-Safe Live Health Checks:** An asynchronous background prober monitors configured HTTP/HTTPS targets with connection-time IP validation, ForwardAuth-aware status matching, and strict per-user SSE filtering so status updates never leak unauthorized applications.
- **Unified Design (`Kronos`):** The Nuxt 4 frontend consumes the [`@aelytud/kronos`](https://github.com/Aelytud/KronosUI) design system layer (`tokens.css`, `kronos.css`, 6 switchable themes, IBM Plex typography, `.u-app` shell, tmux-style status line, and `⌘K` command menu).

---

## Tech Stack

| Layer | Technology |
|---|---|
| **Backend & API** | Rust (`axum`, `reqwest`, `tokio`, `tower`, `schemars`) |
| **Frontend** | Nuxt 4 + TypeScript (`@aelytud/kronos` layer, 6 themes, IBM Plex) |
| **Identity & App Source** | Authentik v3 API (`goauthentik.io/api` OIDC primary; optional Proxy Outpost + Service Account) |
| **Deployment & Config** | Declarative YAML (`autoland.yaml` + JSON Schema), Helm Chart, Multi-arch GHCR containers, OCI Helm release |

---

## Repository Layout

```text
Autoland/
├── Cargo.toml
├── Dockerfile
├── crates/
│   ├── autoland-config/       # Typed YAML config, JSON Schema generator, validation & hot-reload
│   ├── autoland-auth/         # Native OIDC (goauthentik.io/api + chunked AEAD cookies), Trusted Proxy & Dev auth
│   ├── autoland-authentik/    # Authentik v3 API client, check_access evaluator, hardened icon proxy & cache
│   ├── autoland-health/       # Background HTTP/HTTPS prober, SSRF guard & per-user SSE broadcaster
│   ├── autoland-server/       # Axum REST API (/api/v1), SSE, Keto widget bridge & Prometheus /metrics
│   └── autoland-cli/          # Unified binary (serve | validate-config | schema)
├── web/                  # Nuxt 4 + TypeScript frontend (Kronos design system, Topbar + Search-Focus)
├── deploy/
│   └── charts/autoland/       # Official Helm chart (ConfigMap, Deployments, NetPol, Ingress/Gateway, ServiceMonitor)
├── examples/             # Example autoland.yaml configurations
└── docs/                 # Concept, architecture, implementation plan & setup guides
```

---

## Milestones (Implemented)

- **M0 – Foundation & Repo Setup:** Rust Cargo workspace (6 crates), `autoland-config` schema & CLI (`validate-config`, `schema`), Nuxt 4 + `@nuxt/ui` v4 Kronos skeleton, Helm chart skeleton, example `autoland.yaml` manifests, local dev guide, and CI checks.
- **M1 – Core Auth, Authentik Engine & YAML Overlay:** `autoland-auth` (Native OIDC with `goauthentik.io/api` and chunked AEAD cookies, fail-closed `trusted-proxy`, `dev` mode), `autoland-authentik` (paginated user-context catalog + `check_access` evaluator + hardened icon proxy), `autoland-config` hot-reload, and core `/api/v1` endpoints.
- **M2 – Kronos Portal Frontend (`autoland-web`):** Topbar + Search-Focus layout, Grid/Compact views, group filter pills, `Cmd/Ctrl+K` Command Palette, `localStorage` Pinned Favorites & Recently Launched, User Profile popover, and clean loading/empty/error states.
- **M3 – Live Health Checks, Widgets & Observability:** `autoland-health` SSRF-guarded async prober, per-user filtered `/api/v1/status` and SSE stream, live health indicators in UI, Greeting/Clock & optional **Keto Workspaces** widgets, Prometheus `/metrics`, and Helm `ServiceMonitor`.
- **M4 – Hardening, Documentation & Release Readiness:** Logout origin/CSRF checks, rate limiting, Kubernetes `NetworkPolicy` & restricted Pod Security Standards, `values.schema.json`, full operator documentation, multi-arch GHCR builds, and OCI Helm chart release.

---

## Documentation

- [Product & Domain Concept](docs/concept.md) – Vision, scope boundaries, feature set, UX, and milestones
- [Technical Architecture](docs/architecture.md) – System overview, Authentik API flows, stateless cookie design, SSRF-safe health prober, Keto bridge, and deployment model
- [Implementation Plan](docs/plan.md) – Detailed work packages, dependencies, and acceptance criteria for **M0–M4**
- [Local Development Guide](docs/local-dev.md) – Running Autoland locally with `autoland serve --config examples/autoland.dev.yaml` and the Nuxt dev server
- [Authentik Native OIDC Setup](docs/authentik-oidc-setup.md) – Configuring Authentik OAuth2/OIDC Provider with `goauthentik.io/api` and `offline_access`
- [Authentik Proxy Outpost Setup](docs/authentik-proxy-setup.md) – Configuring Authentik Proxy Outpost (`trusted-proxy`) and a read-only service account token
- [Configuration Reference](docs/config-reference.md) – Complete `autoland.yaml` schema ([`autoland.schema.json`](docs/autoland.schema.json)), environment variables, and hot-reload reference
