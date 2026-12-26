# Architecture

Autoland is an application portal. Authentik is the source of truth for applications
and access. `autoland.yaml` adds overlays (groups, ordering, badges, bookmarks, probes). Every
person's own start page is a JSON file on the volume, with a copy in `localStorage`. Recent apps stay
in the browser. Autoland has no database.

Platform concerns (HTTP stack, auth, config loading, telemetry, error format) come from the
shared Kronos crates. See
[KronosUI/docs/platform](https://github.com/Aelytud/KronosUI/tree/main/docs/platform).

```
             ┌──────────── ingress (same host) ─────────────┐
   browser ──┤  /api/*  → autoland (server :8080)           │
             │  /*      → autoland-web (nginx :8080, SPA)    │
             └──────────────────────────────────────────────┘
   autoland server ──► Authentik API (/api/v3)      catalog, check_access, icons
                   ──► health targets (SSRF-safe)   background prober
                   ──► Keto (/api/v1/workspaces)    optional bridge
                   ──► Open-Meteo, news feeds, metrics   widgets
   browser         ──► Halcyon, Homemanager, Keto, Acheron   widgets, with the user's session (CORS)
   Prometheus ──► autoland :9090 /metrics, kubelet ──► :9090 /healthz /readyz
```

## Crates

| Crate | Responsibility |
| --- | --- |
| `autoland-core` | `Config` (platform sections + portal/authentik/overrides/bookmarks/health/widgets/limits), validation, schema |
| `autoland-authentik` | Authentik v3 client (user-token and service-token modes), caches, overlay merge (`merge_portal_catalog`), icon proxy |
| `autoland-health` | Target registry, SSRF-safe prober, broadcast of state changes |
| `autoland-server` | `/api/v1` routes, per-user rate limits, SSE, start pages, widget data, Keto bridge |
| `autoland-cli` | `autoland` binary: startup sequence, config hot reload, subcommands |
| `kronos-*` | Server/admin listeners, middleware, `ApiError`, auth (OIDC, forward auth, local, dev), config loader, telemetry |

## Catalog resolution

Every principal comes from `kronos-auth`. The catalog source depends on how the user signed in:

| Sign-in | Source |
| --- | --- |
| OIDC (`keep_tokens: true`, scope `applications`) | Claim `applications` of userinfo, read with the **user's** access token. A scope mapping in Authentik builds it from the policies. |
| OIDC (`keep_tokens: true`, scope `goauthentik.io/api`) | `GET /api/v3/core/applications/` with the **user's** access token. Authentik filters by policy and expands `%(username)s`. Paginated. |
| Forward auth, local account, API token | **Service token**: resolve the user's pk by username (cached 5 min), list all apps with `superuser_full_list` (cached `catalog_cache_ttl_secs`), then `check_access?for_user=<pk>` per app (bounded concurrency, cached `user_access_cache_ttl_secs`). Placeholders are expanded locally. |
| Dev | `authentik.dev_apps` fixtures, filtered by `allowed_groups` |

`?refresh=true` bypasses the caches and is rate limited per user (`limits.portal_refresh_per_min`).
The merge step hides `overrides.hidden_slugs` and applies the per-app overrides. It adds the
bookmarks the user may see (`allowed_groups`; admins see all), sorts by `group_order` and
`sort_order`, and rewrites icons to `/api/v1/icons/{slug}`.

## Icon proxy

Icon paths from Authentik are resolved against `authentik.internal_url`, with `%(theme)s`
replaced by `dark` or `light`. By default only the Authentik origin is fetched (or
`icon_proxy.allowed_hosts`). The proxy enforces a size limit and an image MIME allow-list, and
keeps a bounded TTL cache. SVG responses carry `Content-Security-Policy: default-src 'none'; sandbox`.
A user can only fetch icons of apps in their own catalog.

## Health prober

- Targets: bookmarks and `overrides.apps.*.probe_url` from the config. Apps the users have
  fetched are added at runtime and expire after `stale_target_ttl_secs`.
- SSRF defence at connection time: a custom DNS resolver rejects loopback, link-local and
  metadata addresses plus `health.ssrf.blocked_cidrs`, which also covers DNS rebinding.
  Redirects are re-checked (and off by default).
- States: `up`, `degraded` (slower than `degraded_threshold_ms`), `down`, `unknown`, `disabled`.
  Responses that are typical for forward auth (`302`, `401`) count as up via `expected_statuses`.
- `/api/v1/status` and the SSE stream `/api/v1/status/events` are filtered to the requesting
  user's catalog. A user never learns that an unauthorized service exists. SSE connections are
  capped per user and globally.

## Start pages and widgets

`home.rs` stores one file per person and one folder of pictures in `homes/`, beside the RBAC store.
File names are derived from the subject. The server checks size and shape of a page; the browser
(`web/src/lib/home.ts`) knows its meaning, fills in defaults and migrates old versions. A page saved
while the server cannot be reached stays in `localStorage` and is sent later.

`widgets.rs` fetches weather, feeds and cluster numbers and caches them. Feeds use the same
connection-time address check as the health prober, so they cannot reach the cluster network.
Cluster numbers are for admins.

## Keto bridge

In `server_proxy` mode the server calls Keto's API. It sends the user identity as Kronos
forward-auth headers plus `shared_secret`, so the Autoland pod CIDR must be in Keto's
`auth.forward_auth.trusted_proxies`. On a timeout or any error the endpoint answers `200` with
`available: false`, so the portal never blocks.

## HTTP API

Platform endpoints (`/api/v1/auth/*`) and the problem+json error format are described in
[KronosUI/docs/platform/api.md](https://github.com/Aelytud/KronosUI/blob/main/docs/platform/api.md).

| Method | Path | Purpose |
| --- | --- | --- |
| GET | `/api/v1/settings` | Portal title and widget settings for the UI (admin URL only for admins) |
| GET | `/api/v1/portal[?refresh=true]` | Merged catalog: `apps`, `groups`, `health`, `healthEnabled`, `refreshedAt` |
| GET | `/api/v1/icons/{slug}[?theme=dark\|light]` | Icon proxy |
| GET | `/api/v1/status` | Health snapshot for the user's apps |
| GET | `/api/v1/status/events` | SSE: `snapshot`, then `update` events |
| GET | `/api/v1/widgets/keto` | Keto workspaces of the user |
| GET, PUT | `/api/v1/home` | The user's own start page |
| POST | `/api/v1/home/pictures` | Keep a picture (JPEG, PNG, WebP) |
| GET | `/api/v1/home/pictures/{id}` | One of the user's own pictures |
| GET | `/api/v1/widgets/places?q=` | Towns for the weather widget |
| GET | `/api/v1/widgets/weather` | Forecast for a place |
| GET | `/api/v1/widgets/feed` | Entries of a news feed |
| GET | `/api/v1/widgets/cluster` | Load of the nodes, admins only |

## Configuration reload

`kronos-config` watches the directory that contains the config file, which handles ConfigMap
symlink swaps, and debounces changes. A valid new config is published to all components (the
health targets are re-synced and `autoland_config_reloads_total` is incremented). An invalid one
is logged and ignored. `server`, `auth` and `telemetry` changes apply on restart.

## Metrics

Besides the platform metrics (`http_requests_total`, `http_request_duration_seconds`):
`autoland_authentik_requests_total`, `autoland_authentik_request_duration_seconds`,
`autoland_health_probe_status{target}`, `autoland_health_probe_duration_seconds{target}`,
`autoland_sse_active_clients`, `autoland_rate_limit_rejections_total`,
`autoland_config_reloads_total`.
