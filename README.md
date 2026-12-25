# Autoland

Application portal: it shows every user exactly the applications Authentik allows them,
plus bookmarks, live health status and a start page that everybody arranges to their liking.

## Features

- **Authentik as source of truth.** It needs no database. With OIDC (`goauthentik.io/api`) the
  catalog is fetched with the user's own token. Behind the proxy outpost it uses a read-only
  service token plus `check_access`.
- **Declarative overlays** in `autoland.yaml`: groups, ordering, badges, tags, hidden apps, and
  bookmarks restricted to groups. Changes are hot reloaded.
- **SSRF-safe health checks** with per-user filtered status and SSE.
- **Hardened icon proxy**: origin allow-list, size and MIME limits, sandboxed SVG.
- **Personal start page**: widgets on a grid (weather, calendar, notes, feeds, status of the other
  Kronos apps and more), background, header, sections and app order. Kept per person on the server.
- **Kronos UI**: search, favorites and recent apps, keyboard control, themes.
- **Sign-in** through the shared Kronos auth: Authentik OIDC, Authentik proxy outpost
  (forward auth), local accounts, and dev mode.

## Architecture

```
crates/autoland-core       config model + validation
crates/autoland-authentik  Authentik client, overlay merge, icon proxy
crates/autoland-health     SSRF-safe prober
crates/autoland-server     /api/v1 routes
crates/autoland-cli        `autoland` binary (serve | validate-config | schema | hash-password)
web/                       SvelteKit SPA (@aelytud/kronos-ui)
```

It is built on the shared Kronos platform crates (`kronos-http`, `kronos-auth`, `kronos-config`,
`kronos-telemetry`). See [docs/architecture.md](docs/architecture.md).

## Quick start

```bash
cargo run --bin autoland -- serve --config examples/autoland.dev.yaml
(cd web && npm install && npm run dev)                          # http://localhost:5173
```

## Configuration

One file, `autoland.yaml`, with secrets in environment variables (`AUTOLAND_AUTH__SESSION__SECRET`, …).
See [docs/configuration.md](docs/configuration.md), [the schema](docs/autoland.schema.json) and
the [platform configuration docs](https://github.com/Aelytud/KronosUI/blob/main/docs/platform/configuration.md).

## Deployment

```bash
helm upgrade --install autoland oci://ghcr.io/aelytud/charts/autoland \
  --set secrets.existingSecret=autoland-env -f my-values.yaml
```

See [docs/deployment.md](docs/deployment.md). It covers the Helm values and the Authentik
OIDC/outpost setup.

## Documentation

- [Architecture](docs/architecture.md)
- [Configuration](docs/configuration.md)
- [Deployment](docs/deployment.md)
- [Development](docs/development.md)
- [Design: concept](docs/design/concept.md), [plan](docs/design/plan.md) (historical)

## License

[PolyForm Noncommercial 1.0.0](LICENSE): free to use, not for commercial purposes
