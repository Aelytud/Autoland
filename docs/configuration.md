# Configuration

Autoland reads one YAML file, `autoland.yaml`. The location comes from `--config` or `AUTOLAND_CONFIG`
(the Helm chart sets `/etc/autoland/autoland.yaml`). The JSON Schema is
[`autoland.schema.json`](autoland.schema.json). Editors pick it up through the
`# yaml-language-server: $schema=…` line in the examples.

The platform sections `server`, `auth` and `telemetry`, the environment overrides and the
validation rules are shared by every Kronos app. They are described in
[KronosUI/docs/platform/configuration.md](https://github.com/Aelytud/KronosUI/blob/main/docs/platform/configuration.md)
and [authentication.md](https://github.com/Aelytud/KronosUI/blob/main/docs/platform/authentication.md).

```bash
autoland validate-config --config examples/autoland.yaml   # load + validate (incl. env overrides)
autoland schema --output docs/autoland.schema.json          # regenerate the schema
```

## Examples

| File | Use |
| --- | --- |
| [`examples/autoland.yaml`](../examples/autoland.yaml) | Production: Authentik OIDC |
| [`examples/autoland.forward-auth.yaml`](../examples/autoland.forward-auth.yaml) | Behind the Authentik proxy outpost |
| [`examples/autoland.dev.yaml`](../examples/autoland.dev.yaml) | Local development without Authentik |

## Secrets (environment only)

| Variable | When |
| --- | --- |
| `AUTOLAND_AUTH__SESSION__SECRET` | OIDC or local accounts (≥ 32 chars, `openssl rand -base64 48`) |
| `AUTOLAND_AUTH__OIDC__CLIENT_SECRET` | OIDC with a confidential client |
| `AUTOLAND_AUTH__FORWARD_AUTH__SHARED_SECRET` | optional, forward auth defence in depth |
| `AUTOLAND_AUTHENTIK__API_TOKEN` | forward auth / local accounts (read-only service account) |
| `AUTOLAND_WIDGETS__KETO__SHARED_SECRET` | Keto widget in `server_proxy` mode |

## Autoland-specific rules

- **OIDC needs `auth.oidc.keep_tokens: true`.** The scopes must include `applications` or
  `goauthentik.io/api` (plus `groups`, and `offline_access` for refresh). Autoland lists the
  applications with the user's own Authentik token, so no service account is needed. Prefer
  `applications`, see [deployment.md](deployment.md): with `goauthentik.io/api` the tokens that
  Autoland holds can do everything their users can do in Authentik.
- **Forward auth and local accounts need `authentik.api_token`.** The token is used to resolve
  the user and call `check_access` per application.
- **Dev users** (`auth.dev`) get `authentik.dev_apps` instead of Authentik data.
- Roles: `auth.roles.admin` decides who sees `portal.authentik_admin_url` and all bookmarks.

## Sections

| Section | Purpose | Hot reload |
| --- | --- | --- |
| `server`, `auth`, `telemetry` | Platform (see above) | restart |
| `limits` | `portal_refresh_per_min` (12), `icons_per_min` (120), per user | yes |
| `portal` | Title, subtitle, `default_density` (`grid`/`compact`), `open_links_in_new_tab_default`, `authentik_user_settings_url`, `authentik_admin_url` | yes |
| `authentik` | `internal_url`, `public_url`, `api_token`, `request_timeout_ms`, `catalog_cache_ttl_secs`, `user_access_cache_ttl_secs`, `check_access_concurrency`, `icon_proxy`, `dev_apps` | yes¹ |
| `overrides` | `hidden_slugs`, `group_order`, `groups.<name>.{title,icon}`, `apps.<slug>.{group,sort_order,tags,badge,probe_url,probe_expected_status,probe_disabled,…}` | yes |
| `bookmarks` | Extra entries (`id`, `name`, `group`, `url`, `icon`, `allowed_groups`, `probe_*`) | yes |
| `health` | Prober: `enabled`, `interval_secs`, `timeout_ms`, `concurrency`, `degraded_threshold_ms`, `expected_statuses`, `follow_redirects`, `ssrf.{block_loopback,block_link_local,blocked_cidrs}` | yes |
| `widgets` | `greeting.{enabled,clock_format,show_stats_summary}`, `keto.{enabled,mode,base_url,public_url,timeout_ms,shared_secret_header,shared_secret}`, `weather.{enabled,forecast_url,places_url}`, `feeds.enabled`, `cluster.metrics_url` | yes |

¹ `request_timeout_ms` applies on restart.

Hot reload: when the config file changes (ConfigMap update), Autoland validates the new file and
applies it. If it is invalid, Autoland keeps the old config and logs the errors.

## Personal start pages

Everybody arranges their own page: widgets, background, header, sections and apps. The server keeps
it next to the RBAC file, in `homes/` in the folder of `rbac_store_path`. Without `rbac_store_path`
the pages live in memory and are gone after a restart; the browser then sends its own copy again, without own pictures.
Use a persistent volume. With a `ReadWriteOnce` volume run one replica.

A page is at most 512 KB with 100 widgets. A person may keep 40 pictures of up to 1.8 MB each.
Pictures that no page uses are deleted after a day.

## Widgets

| Widget | Needs |
| --- | --- |
| Clock, calendar, countdown, web search, one app, several apps, links, app status, note, to-do list, picture | nothing |
| Web page | The other page must allow to be embedded, and must use https. |
| Weather | `widgets.weather.enabled` (default on). The server asks Open-Meteo, or a server with the same API in `forecast_url` and `places_url`. |
| News | `widgets.feeds.enabled` (default on). The server reads the feed. Private and local addresses are refused. |
| Servers | `widgets.cluster.metrics_url`: Prometheus or VictoriaMetrics with node exporter and kube-state-metrics. Admins only. |
| Halcyon, Homemanager, Keto, Acheron | The browser asks the app itself, with the session of the user. The app must list the address of Autoland in its `server.cors_allowed_origins`. |

A widget that cannot get its data says why and stays in its place.

## Admin tools

Tools for running the homelab stand in their own section at the end. The group of an app decides:

- A group that starts with `admin`, `infra`, `ops` or `monitoring` makes it an admin tool.
- A group that starts with `app`, `everyone`, `everyday` or `family` makes it an everyday app.
- With any other group, known tools such as Grafana, Headlamp, AIOStreams, Argo CD and Proxmox count as admin tools.

Set the group in Authentik or with `overrides.apps.<slug>.group`. This only sorts the page. Who may
open an app is decided by the policies in Authentik, and apps without access are not shown.

## Keto bridge

- `server_proxy` (default): Autoland calls `<base_url>/api/v1/workspaces` as the user, using
  Keto's forward-auth headers plus `shared_secret`.
- `browser_direct`: the browser calls `<public_url>` directly. This needs CORS on Keto and is the
  reason the web CSP allows `connect-src https:`.

## Migrating from the pre-Kronos format

The old camelCase keys are rejected (`deny_unknown_fields`). Mapping:

| Old | New |
| --- | --- |
| `server.bindAddr` | `server.bind` |
| `server.refreshRateLimitPerMin` / `iconRateLimitPerMin` | `limits.portal_refresh_per_min` / `limits.icons_per_min` |
| `logging.{level,format}` | `telemetry.{log_level,log_format}` |
| `auth.mode: oidc` + `auth.oidc.*` | `auth.oidc.enabled: true` + snake_case keys, `keep_tokens: true` |
| `auth.mode: trusted-proxy` + `auth.trustedProxy.trustedCidrs` | `auth.forward_auth.{enabled,trusted_proxies}` |
| `auth.mode: dev` + `auth.dev.devApps` | `auth.dev.enabled` + `authentik.dev_apps` |
| `auth.adminGroups` | `auth.roles.admin` |
| `auth.sessionSecret` / `AUTOLAND_SESSION_SECRET` | `AUTOLAND_AUTH__SESSION__SECRET` |
| `AUTOLAND_OIDC_CLIENT_SECRET` | `AUTOLAND_AUTH__OIDC__CLIENT_SECRET` |
| `AUTOLAND_AUTHENTIK_API_TOKEN` | `AUTOLAND_AUTHENTIK__API_TOKEN` |
| `widgets.keto.trustedProxyHeaderSecret{Name,Value}` | `widgets.keto.shared_secret_header` / `shared_secret` |
| `widgets.keto.mode: server-proxy` | `server_proxy` |
| `/auth/login`, `/auth/callback`, `/api/v1/me` | `/api/v1/auth/oidc/login`, `/api/v1/auth/oidc/callback`, `/api/v1/auth/me` + `/api/v1/settings` |
