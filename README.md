# Eos

**Eos** is a lightweight, zero-database, Kubernetes-native application portal powered directly by the **Authentik Applications API**—built with **Rust**, **Nuxt 4**, and declarative **YAML** configuration in the **Kronos** design system.

Eos establishes the foundational UI design conventions and GitOps deployment workflow for the homelab platform alongside [`Aelytud/Keto`](https://github.com/Aelytud/Keto), replacing heavy, database-backed dashboards like Homarr or Heimdall with a fast, strictly authorized, zero-maintenance portal.

---

## Core Principles

- **Zero Database (Authentik as Single Source of Truth):** Eos stores no persistent state of its own. Applications, launch URLs, icons, descriptions, and user access policies are fetched live from the Authentik Applications API.
- **Stateless & Dual-Mode Zero-Trust Auth:** Primary authentication uses **Native OIDC** with Authentik's `goauthentik.io/api` scope—querying only what the signed-in user is permitted to see without requiring a static superuser token. Session state lives in compressed, AES-256-GCM encrypted, automatically chunked `HttpOnly` cookies (multi-replica ready without Redis). Optional **Trusted Proxy** mode supports Authentik Proxy Outposts with fail-closed peer CIDR verification and a read-only service token.
- **Declarative YAML & GitOps Overlays:** Portal branding, hidden slugs, explicit group ordering, custom tags/badges, internal health-probe URLs, and RBAC-scoped extra bookmarks live in a single validated `eos.yaml` file (`ConfigMap`-friendly with atomic hot-reload).
- **SSRF-Safe Live Health Checks:** An asynchronous background prober monitors configured HTTP/HTTPS targets with connection-time IP validation, ForwardAuth-aware status matching, and strict per-user SSE filtering so status updates never leak unauthorized applications.
- **Unified Design (`Kronos`):** The Nuxt 4 frontend adopts the visual tokens and component design of [`Aelytud/Kronos`](https://github.com/Aelytud/Kronos) (`@nuxt/ui` v4, Zinc/Emerald dark palette) in a fast, keyboard-centric **Topbar + Search-Focus** portal layout.

---

## Tech Stack

| Layer | Technology |
|---|---|
| **Backend & API** | Rust (`axum`, `reqwest`, `tokio`, `tower`, `schemars`) |
| **Frontend** | Nuxt 4 + TypeScript (`@nuxt/ui` v4, Tailwind CSS v4, `Kronos` design tokens) |
| **Identity & App Source** | Authentik v3 API (`goauthentik.io/api` OIDC primary; optional Proxy Outpost + Service Account) |
| **Deployment & Config** | Declarative YAML (`eos.yaml` + JSON Schema), Helm Chart, Multi-arch GHCR containers, OCI Helm release |

---

## Planned Repository Layout

```text
Eos/
├── Cargo.toml
├── Dockerfile
├── crates/
│   ├── eos-config/       # Typed YAML config, JSON Schema generator, validation & hot-reload
│   ├── eos-auth/         # Native OIDC (goauthentik.io/api + chunked AEAD cookies), Trusted Proxy & Dev auth
│   ├── eos-authentik/    # Authentik v3 API client, check_access evaluator, hardened icon proxy & cache
│   ├── eos-health/       # Background HTTP/HTTPS prober, SSRF guard & per-user SSE broadcaster
│   ├── eos-server/       # Axum REST API (/api/v1), SSE, Keto widget bridge & Prometheus /metrics
│   └── eos-cli/          # Unified binary (serve | validate-config | schema)
├── web/                  # Nuxt 4 + TypeScript frontend (Kronos design system, Topbar + Search-Focus)
├── deploy/
│   └── charts/eos/       # Official Helm chart (ConfigMap, Deployments, NetPol, Ingress/Gateway, ServiceMonitor)
├── examples/             # Example eos.yaml configurations
└── docs/                 # Concept, architecture, implementation plan & setup guides
```

---

## Roadmap (Milestones)

- **M0 – Foundation & Repo Setup:** Rust Cargo workspace (6 crates), `eos-config` schema & CLI (`validate-config`, `schema`), Nuxt 4 + `@nuxt/ui` v4 Kronos skeleton, Helm chart skeleton, example `eos.yaml` manifests, local dev guide, and CI checks.
- **M1 – Core Auth, Authentik Engine & YAML Overlay:** `eos-auth` (Native OIDC with `goauthentik.io/api` and chunked AEAD cookies, fail-closed `trusted-proxy`, `dev` mode), `eos-authentik` (paginated user-context catalog + `check_access` evaluator + hardened icon proxy), `eos-config` hot-reload, and core `/api/v1` endpoints.
- **M2 – Kronos Portal Frontend (`eos-web`):** Topbar + Search-Focus layout, Grid/Compact views, group filter pills, `Cmd/Ctrl+K` Command Palette, `localStorage` Pinned Favorites & Recently Launched, User Profile popover, and clean loading/empty/error states.
- **M3 – Live Health Checks, Widgets & Observability:** `eos-health` SSRF-guarded async prober, per-user filtered `/api/v1/status` and SSE stream, live health indicators in UI, Greeting/Clock & optional **Keto Workspaces** widgets, Prometheus `/metrics`, and Helm `ServiceMonitor`.
- **M4 – Hardening, Documentation & Release Readiness:** Logout origin/CSRF checks, rate limiting, Kubernetes `NetworkPolicy` & restricted Pod Security Standards, `values.schema.json`, full operator documentation, multi-arch GHCR builds, and OCI Helm chart release.

---

## Documentation

- [Product & Domain Concept](docs/concept.md) – Vision, scope boundaries, feature set, UX, and milestones
- [Technical Architecture](docs/architecture.md) – System overview, Authentik API flows, stateless cookie design, SSRF-safe health prober, Keto bridge, and deployment model
- [Implementation Plan](docs/plan.md) – Detailed work packages, dependencies, and acceptance criteria for **M0–M4**
- [Local Development Guide](docs/local-dev.md) – Running Eos locally with `eos serve --config examples/eos.dev.yaml` and the Nuxt dev server
- [Authentik Native OIDC Setup](docs/authentik-oidc-setup.md) – Configuring Authentik OAuth2/OIDC Provider with `goauthentik.io/api` and `offline_access`
- [Authentik Proxy Outpost Setup](docs/authentik-proxy-setup.md) – Configuring Authentik Proxy Outpost (`trusted-proxy`) and a read-only service account token
- [Configuration Reference](docs/config-reference.md) – Complete `eos.yaml` schema ([`eos.schema.json`](docs/eos.schema.json)), environment variables, and hot-reload reference
