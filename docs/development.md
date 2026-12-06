# Development

Requirements: the Rust toolchain from `rust-toolchain.toml` (installed by rustup automatically),
Node 24, and a checkout of [KronosUI](https://github.com/Aelytud/KronosUI) next to this repo
until the Kronos crates are consumed via git tag.

```bash
# KronosUI/packages/ui: build the local kronos-ui package once
(cd ../KronosUI/packages/ui && npm ci && npm run pack:local)

cargo run --bin autoland -- serve --config examples/autoland.dev.yaml   # API :8080, admin :9090
(cd web && npm install && npm run dev)                                  # http://localhost:5173
```

`autoland.dev.yaml` enables `auth.dev`: every request is the user `alex` (groups `users`, `admins`),
and the catalog comes from `authentik.dev_apps`. No Authentik instance is needed. The Vite dev
server proxies `/api` to `127.0.0.1:8080`.

## Checks (same as CI)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --bin autoland -- schema --output docs/autoland.schema.json   # commit when changed
(cd web && npm run check && npm run lint:kronos && npm run build)
helm lint --strict deploy/charts/autoland
```

## Layout

| Path | Content |
| --- | --- |
| `crates/autoland-core` | `Config` (all sections + validation) |
| `crates/autoland-authentik` | Authentik API client, catalog caching, overlay merge, icon proxy |
| `crates/autoland-health` | SSRF-safe health prober, per-user status registry |
| `crates/autoland-server` | `/api/v1` routes (portal, icons, status + SSE, settings, Keto widget) |
| `crates/autoland-cli` | `autoland` binary: `serve`, `validate-config`, `schema`, `hash-password` |
| `web/` | SvelteKit SPA (`lib/api`, `lib/state`, `lib/types`, `routes/login`) |
