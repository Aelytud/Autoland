# Autoland – Local Development Guide

This guide explains how to run the **Autoland** backend (`autoland`) and **Kronos** frontend (`autoland-web`) locally without a Kubernetes cluster or an external database.

---

## 1. Prerequisites

- **Rust** `1.95+` (`rustc`, `cargo`)
- **Node.js** `24+` and `npm`
- Optional for Kubernetes chart validation: **Helm** `v3.14+` / `v4+`

---

## 2. Running in Offline `dev` Mode (Fastest Start)

`examples/autoland.dev.yaml` configures `auth.mode: dev`, a mock user (`alex` in groups `users`, `admins`), built-in homelab sample applications, and a sample `Proxmox VE` bookmark.

### Terminal 1 – Start the Rust Backend

```bash
cargo run --bin autoland -- serve --config examples/autoland.dev.yaml
```

The backend listens on `http://127.0.0.1:8080`. Useful verification URLs:
- `http://127.0.0.1:8080/healthz`
- `http://127.0.0.1:8080/readyz`
- `http://127.0.0.1:8080/api/v1/me`
- `http://127.0.0.1:8080/api/v1/portal`
- `http://127.0.0.1:8080/metrics`

### Terminal 2 – Start the SvelteKit 2 Frontend

```bash
cd web
npm ci
npm run dev
```

Open `http://localhost:5173` (or the port printed by Vite). Vite automatically proxies `/api/*` and `/auth/*` requests to `http://127.0.0.1:8080` (`AUTOLAND_API_TARGET`).

> **Local KronosUI development:** `web/package.json` references the packed `@aelytud/kronos-ui` tarball in `../../KronosUI/.local-pkgs/` so installs work without symlinks across drives. Run `npm run pack:local` in `KronosUI` after updating Kronos components, or switch to `"^0.1.0"` with `web/.npmrc` once published to your GitLab npm registry.

---

## 3. Testing with Live Authentik (OIDC)

1. Configure an Authentik OAuth2/OIDC provider with redirect URI `http://localhost:3000/auth/callback` and `goauthentik.io/api` in **Allowed Scopes** (see [Authentik OIDC Setup](authentik-oidc-setup.md)).
2. Copy `examples/autoland.oidc.yaml` to `autoland.local.yaml`, update `server.publicUrl: "http://localhost:3000"`, `auth.cookieSecure: false`, `auth.oidc.issuerUrl`, `auth.oidc.redirectUrl`, and `authentik.internalUrl` / `publicUrl`.
3. Inject secrets via environment variables and start both processes:

```bash
export AUTOLAND_SESSION_SECRET="$(openssl rand -hex 32)"
export AUTOLAND_OIDC_CLIENT_SECRET="<your-client-secret>"
cargo run --bin autoland -- serve --config autoland.local.yaml
```

---

## 4. Quality Checks, Schema & Tests

Run the exact CI checks locally before committing:

```bash
# Rust formatting, strict lints, and all unit/integration tests
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Validate YAML examples and verify JSON Schema is up to date
cargo run --bin autoland -- validate-config --file examples/autoland.oidc.yaml
cargo run --bin autoland -- validate-config --file examples/autoland.trusted-proxy.yaml
cargo run --bin autoland -- validate-config --file examples/autoland.dev.yaml
cargo run --bin autoland -- schema --output docs/autoland.schema.json

# Frontend check, build, and Kronos lint
cd web && npm run check && npm run build && npm run lint:kronos

# Helm chart lint and template verification
helm lint deploy/charts/autoland
helm template autoland deploy/charts/autoland > /dev/null
```
