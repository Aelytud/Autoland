# Autoland – Authentik Native OIDC Setup (`oidc`)

Native OIDC with the **`goauthentik.io/api`** scope is the **recommended primary authentication mode** for Autoland. Because Authentik issues a user-scoped API token during login, Autoland queries `/api/v3/core/applications/` directly as the signed-in user and requires **no static superuser or service-account token**.

---

## 1. Create the OAuth2/OpenID Provider in Authentik

1. Open Authentik Admin (`Applications -> Providers -> Create -> OAuth2/OpenID Provider`):
   - **Name:** `autoland-portal`
   - **Authentication flow:** `default-authentication-flow`
   - **Authorization flow:** `default-provider-authorization-implicit-consent` (or explicit consent)
   - **Client type:** `Confidential` (recommended) or `Public` (PKCE is always enforced)
   - **Client ID:** `autoland-portal`
   - **Client Secret:** save for `AUTOLAND_OIDC_CLIENT_SECRET`
   - **Redirect URIs/Origins (Strict):**
     - `https://autoland.example.com/auth/callback`
   - **Signing Key:** select an RSA/ECDSA signing certificate
   - **Advanced protocol settings -> Scopes:** ensure the following scopes are selected:
     - `openid`
     - `profile`
     - `email`
     - `groups`
     - `goauthentik.io/api` *(required for user-scoped catalog API calls)*
     - `offline_access` *(recommended for transparent background token refresh)*
   - **Access token validity:** `minutes=10` (or default; Autoland refreshes automatically before expiry)

2. Create an Application (`Applications -> Applications -> Create`):
   - **Name:** `Autoland Portal`
   - **Slug:** `autoland` *(add `autoland` to `overrides.hiddenSlugs` so the portal doesn't list itself)*
   - **Provider:** `autoland-portal`
   - **Launch URL:** `https://autoland.example.com`

---

## 2. Stateless Session Cookies (How Autoland Handles Token Size)

Authentik JWT access + refresh tokens with group claims often exceed the 4 KiB browser cookie limit. `autoland-auth` solves this without Redis or a database by:
1. Deflate-compressing the session JSON payload,
2. Encrypting it with **AES-256-GCM AEAD** (keyed via `AUTOLAND_SESSION_SECRET`), and
3. Automatically splitting oversized values across `HttpOnly; Secure; SameSite=Lax` cookie chunks (`autoland_session`, `autoland_session.0`, `autoland_session.1`, ...).

> Ensure your Ingress / Gateway API allows normal cookie header sizes (default 8–16 KiB buffer sizes in NGINX/Envoy/Traefik are sufficient).

---

## 3. Configure Autoland Helm Values

```yaml
portal:
  title: "Autoland"
  subtitle: "Homelab Platform Portal"
  authentikUserSettingsUrl: "https://auth.example.com/if/user/#/settings"
  authentikAdminUrl: "https://auth.example.com/if/admin/"

auth:
  mode: oidc
  adminGroups:
    - admins
    - autoland-admins
  cookieSecure: true
  # Recommended: manage secrets externally and reference via existingSecret
  existingSecret: "autoland-secrets"
  oidc:
    issuerUrl: "https://auth.example.com/application/o/autoland/"
    clientId: "autoland-portal"
    redirectUrl: "https://autoland.example.com/auth/callback"
    scopes:
      - openid
      - profile
      - email
      - groups
      - goauthentik.io/api
      - offline_access
    groupsClaim: groups
    postLoginRedirect: "/"

authentik:
  internalUrl: "http://authentik-server.authentik.svc.cluster.local:9000"
  publicUrl: "https://auth.example.com"
```

Create the referenced Kubernetes Secret (`autoland-secrets`) containing:

```bash
kubectl create secret generic autoland-secrets -n autoland-system \
  --from-literal=AUTOLAND_SESSION_SECRET="$(openssl rand -hex 32)" \
  --from-literal=AUTOLAND_OIDC_CLIENT_SECRET="<authentik-client-secret>"
```
