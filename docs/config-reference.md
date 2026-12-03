# Eos – Configuration Reference (`eos.yaml`)

Eos is configured declaratively via a single YAML file (`eos.yaml`), validated against the generated JSON Schema ([`eos.schema.json`](eos.schema.json)), and supports zero-downtime hot-reloading in Kubernetes (`ConfigMap` symlink swaps).

You can validate any configuration file locally with:

```bash
eos validate-config --file eos.yaml
```

---

## 1. Environment Variable Overrides (Secrets)

Sensitive values should never be committed to Git. Inject them via environment variables (or a Kubernetes Secret referenced via `auth.existingSecret`):

| Environment Variable | Overrides YAML Path | Required When |
|---|---|---|
| `EOS_CONFIG` | CLI `--config` default path | Always (`eos serve`) |
| `EOS_BIND_ADDR` | `server.bindAddr` | Optional |
| `EOS_PUBLIC_URL` | `server.publicUrl` | Optional |
| `EOS_AUTH_MODE` | `auth.mode` (`oidc` / `trusted-proxy` / `dev`) | Optional |
| `EOS_SESSION_SECRET` | `auth.sessionSecret` | `auth.mode: oidc` |
| `EOS_OIDC_CLIENT_SECRET` | `auth.oidc.clientSecret` | Confidential OIDC client |
| `EOS_AUTHENTIK_API_TOKEN` | `authentik.apiToken` | `auth.mode: trusted-proxy` |
| `EOS_PROXY_SHARED_SECRET` | `auth.trustedProxy.sharedSecretValue` | When `sharedSecretHeader` is set |
| `EOS_KETO_PROXY_SECRET` | `widgets.keto.trustedProxyHeaderSecretValue` | Optional Keto `server-proxy` secret |

---

## 2. Top-Level Sections

### `server`

| Field | Default | Description |
|---|---|---|
| `bindAddr` | `"0.0.0.0:8080"` | Listen address for `eos-server`. |
| `publicUrl` | `null` | Canonical portal origin used for CSRF `Origin`/`Referer` validation on `POST /auth/logout`. |
| `corsOrigins` | `[]` | Optional explicit CORS origins. |
| `refreshRateLimitPerMin` | `12` | Per-user sliding-window limit for forced refreshes (`?refresh=true`). |
| `iconRateLimitPerMin` | `120` | Per-user sliding-window limit for `/api/v1/icons/{slug}`. |

### `logging`

| Field | Default | Description |
|---|---|---|
| `format` | `"json"` | `json` (production) or `pretty` (local dev). |
| `level` | `"info"` | `tracing` filter directive (overridden by `RUST_LOG`). |

### `portal`

| Field | Default | Description |
|---|---|---|
| `title` | `"Eos"` | Header title displayed in the Kronos topbar. |
| `subtitle` | `"Application Portal"` | Subtitle displayed below the brand title. |
| `defaultDensity` | `"grid"` | Default card layout (`grid` or `compact`) before user preference override. |
| `openLinksInNewTabDefault` | `true` | Default link opening behavior when not specified by Authentik or overrides. |
| `authentikUserSettingsUrl` | `null` | Shortcut link inside the user profile popover. |
| `authentikAdminUrl` | `null` | Admin Console shortcut shown only when `principal.isAdmin` is true. |

### `auth`

- `mode`: `oidc` (default), `trusted-proxy`, or `dev`.
- `adminGroups`: Groups granting `isAdmin: true` and access to admin shortcuts (`["admins", "eos-admins"]`).
- `sessionCookieName`: Base cookie name (`"eos_session"`). Chunks use `<name>.0`, `<name>.1`, ... when payload exceeds 3800 bytes.
- `sessionTtlSecs`: Session cookie lifetime in seconds (`28800`).
- `tokenRefreshSkewSecs`: Refresh window before access token expiry (`60`).
- `cookieSecure`: Sets `Secure` cookie attribute (`true`; set `false` only for plain HTTP `localhost`).
- `cookieDomain`: Optional explicit cookie domain.
- `oidc`: `issuerUrl`, `clientId`, `clientSecret`, `redirectUrl`, `scopes`, `groupsClaim`, `postLoginRedirect`, `endSessionUrl`.
- `trustedProxy`: `trustedCidrs`, `sharedSecretHeader`, `sharedSecretValue`, `usernameHeader`, `uidHeader`, `emailHeader`, `groupsHeader`, `groupsSeparator`.
- `dev`: `uid`, `username`, `email`, `groups`, and optional `devApps` fixture list.

### `authentik`

- `internalUrl`: Cluster-internal Authentik base URL (e.g., `http://authentik-server.authentik.svc.cluster.local:9000`).
- `publicUrl`: Public Authentik URL fallback.
- `requestTimeoutMs`: Upstream Authentik request timeout (`5000`).
- `catalogCacheTtlSecs`: Full catalog cache TTL in `trusted-proxy` mode (`60`).
- `userAccessCacheTtlSecs`: Per-user access evaluation cache TTL (`30`).
- `checkAccessConcurrency`: Max parallel `check_access` calls per uncached user fetch (`10`).
- `iconProxy`: `enabled` (`true`), `allowExternalHosts` (`false`), `allowedHosts` (`[]`), `maxSizeBytes` (`524288`), `cacheTtlSecs` (`600`), `maxCacheEntries` (`256`).

### `overrides` & `bookmarks`

- `overrides.hiddenSlugs`: List of Authentik slugs excluded from the portal (e.g., `["eos"]`).
- `overrides.groupOrder`: Explicit ordering of group sections; remaining groups sort alphabetically afterward.
- `overrides.groups.<name>`: Optional `{ title, icon }` (`i-lucide-*` or `i-mdi-*`).
- `overrides.apps.<slug>`: Optional `{ name, group, sortOrder, icon, description, tags, badge, openInNewTab, probeUrl, probeExpectedStatus, probeDisabled }`.
- `bookmarks[]`: Static links `{ id, name, group, url, icon, description, tags, badge, openInNewTab, sortOrder, allowedGroups, probeUrl, probeExpectedStatus, probeDisabled }`.

### `health`

- `enabled`: Enable background HTTP/HTTPS probing (`true`).
- `intervalSecs`: Probe cycle interval (`30`).
- `timeoutMs`: Per-target request timeout (`2500`).
- `concurrency`: Max concurrent probes (`12`).
- `degradedThresholdMs`: Latency threshold above which `up` becomes `degraded` (`1200`).
- `staleTargetTtlSecs`: Eviction TTL for unused dynamic targets (`900`).
- `followRedirects`: Follow HTTP redirects (`false` by default for ForwardAuth compatibility).
- `expectedStatuses`: HTTP codes classified as healthy (`[200, 204, 301, 302, 303, 307, 308, 401]`).
- `allowTlsInsecure`: Skip TLS verification for self-signed homelab certs (`false`).
- `ssrf`: `{ blockLoopback: true, blockLinkLocal: true, blockedCidrs: ["169.254.169.254/32", "100.100.100.200/32", "fe80::/10"] }`.

### `widgets`

- `greeting`: `{ enabled: true, clockFormat: "24h" | "12h", showStatsSummary: true }`.
- `keto`: `{ enabled: false, mode: "server-proxy" | "browser-direct", baseUrl, publicUrl, timeoutMs: 2000, trustedProxyHeaderSecretName, trustedProxyHeaderSecretValue }`.

---

## 3. Hot-Reload Behavior

When `eos serve --config /etc/eos/eos.yaml` runs with a config file present, a polling watcher checks the SHA-256 content digest every 2 seconds (compatible with Kubernetes `ConfigMap` `..data` symlink rotations).

- **Valid updates** swap the active `AppConfig` atomically and synchronize static health targets without dropping HTTP/SSE connections.
- **Invalid updates** (syntax errors or failed semantic validation) are logged, recorded via `eos_config_reloads_total{outcome="failed"}`, and rejected while keeping the last known-good configuration active.
