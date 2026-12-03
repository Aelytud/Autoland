# Eos – Local Development Guide

This guide explains how to run the **Eos** backend (`eos`) and **Kronos** frontend (`eos-web`) locally without a Kubernetes cluster or an external database.

---

## 1. Prerequisites

- **Rust** `1.95+` (`rustc`, `cargo`)
- **Node.js** `24+` and `npm`
- Optional for Kubernetes chart validation: **Helm** `v3.14+` / `v4+`

---

## 2. Running in Offline `dev` Mode (Fastest Start)

`examples/eos.dev.yaml` configures `auth.mode: dev`, a mock user (`alex` in groups `users`, `admins`), built-in homelab sample applications, and a sample `Proxmox VE` bookmark.

### Terminal 1 – Start the Rust Backend

```bash
cargo run --bin eos -- serve --config examples/eos.dev.yaml
```

The backend listens on `http://127.0.0.1:8080`. Useful verification URLs:
- `http://127.0.0.1:8080/healthz`
- `http://127.0.0.1:8080/readyz`
- `http://127.0.0.1:8080/api/v1/me`
- `http://127.0.0.1:8080/api/v1/portal`
- `http://127.0.0.1:8080/metrics`

### Terminal 2 – Start the Nuxt 4 Frontend

```bash
cd web
npm ci
npm run dev
```

Open `http://localhost:3000`. Nitro automatically proxies `/api/*` and `/auth/*` requests to `http://127.0.0.1:8080` (`runtimeConfig.apiProxyTarget`).

---

## 3. Testing with Live Authentik (OIDC)

1. Configure an Authentik OAuth2/OIDC provider with redirect URI `http://localhost:3000/auth/callback` and `goauthentik.io/api` in **Allowed Scopes** (see [Authentik OIDC Setup](authentik-oidc-setup.md)).
2. Copy `examples/eos.oidc.yaml` to `eos.local.yaml`, update `server.publicUrl: "http://localhost:3000"`, `auth.cookieSecure: false`, `auth.oidc.issuerUrl`, `auth.oidc.redirectUrl`, and `authentik.internalUrl` / `publicUrl`.
3. Inject secrets via environment variables and start both processes:

```bash
export EOS_SESSION_SECRET="$(openssl rand -hex 32)"
export EOS_OIDC_CLIENT_SECRET="<your-client-secret>"
cargo run --bin eos -- serve --config eos.local.yaml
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
cargo run --bin eos -- validate-config --file examples/eos.oidc.yaml
cargo run --bin eos -- validate-config --file examples/eos.trusted-proxy.yaml
cargo run --bin eos -- validate-config --file examples/eos.dev.yaml
cargo run --bin eos -- schema --output docs/eos.schema.json

# Frontend typecheck and production build
cd web && npm run typecheck && npm run build

# Helm chart lint and template verification
helm lint deploy/charts/eos
helm template eos deploy/charts/eos > /dev/null
```
