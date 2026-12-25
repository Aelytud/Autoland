# Development

Requirements: the Rust toolchain from `rust-toolchain.toml` (installed by rustup automatically),
and Node 24. The Kronos crates and `@aelytud/kronos-ui` come from the KronosUI release (git tag /
release tarball). Changes to the Kronos platform itself: see KronosUI `docs/platform/delivery.md` (local path
dependencies, never committed).

```bash
cargo run --bin autoland -- serve --config examples/autoland.dev.yaml   # API :8080, admin :9090
(cd web && npm install && npm run dev)                                  # http://localhost:5173
```

`autoland.dev.yaml` enables `auth.dev`: every request is the user `alex` (groups `users`, `admins`),
and the catalog comes from `authentik.dev_apps`. No Authentik instance is needed. The Vite dev
server proxies `/api` to `127.0.0.1:8080`.

`(cd web && npm run dev:mock)` runs the frontend alone, with made-up data for every widget.

## Checks (same as CI)

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo run --bin autoland -- schema --output docs/autoland.schema.json   # commit when changed
(cd web && npm run check && npm run lint:kronos && npm test && npm run build)
helm lint --strict deploy/charts/autoland
```

## Layout

| Path | Content |
| --- | --- |
| `crates/autoland-core` | `Config` (all sections + validation) |
| `crates/autoland-authentik` | Authentik API client, catalog caching, overlay merge, icon proxy |
| `crates/autoland-health` | SSRF-safe health prober, per-user status registry |
| `crates/autoland-server` | `/api/v1` routes (portal, icons, status + SSE, settings, start pages, widget data) |
| `crates/autoland-cli` | `autoland` binary: `serve`, `validate-config`, `schema`, `hash-password` |
| `web/` | SvelteKit SPA (`lib/api`, `lib/state`, `lib/widgets`, `lib/home.ts` for the stored page, `dev/mock-api.ts`) |
