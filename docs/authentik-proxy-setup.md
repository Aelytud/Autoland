# Autoland – Authentik Proxy Outpost Setup (`trusted-proxy`)

This guide explains how to deploy **Autoland** behind an **Authentik Proxy Outpost** using ForwardAuth (`auth.mode: trusted-proxy`).

---

## 1. Prerequisites

- Authentik installed in your cluster with an **Embedded Outpost** or standalone **Kubernetes Proxy Outpost**.
- Ingress Controller (NGINX, Traefik, Envoy/Gateway API) forwarding `X-authentik-*` identity headers to `autoland-web` / `autoland-server`.
- A dedicated **read-only Authentik Service Account** token (`AUTOLAND_AUTHENTIK_API_TOKEN`) so Autoland can evaluate `check_access?for_user=<pk>` for the signed-in user.

---

## 2. Create the Authentik Proxy Provider

1. In Authentik Admin (`Applications -> Providers -> Create -> Proxy Provider`):
   - **Name:** `autoland-proxy`
   - **Mode:** `Forward auth (single application)`
   - **External host:** `https://autoland.example.com`
   - **Authentication flow:** `default-authentication-flow`
2. Bind the provider to an Application (`Autoland Portal`, slug `autoland`) and assign it to your **Outpost**.

---

## 3. Create a Least-Privilege Read-Only Service Account

Because Authentik's `GET /api/v3/core/applications/` endpoint filters by the requesting token's identity rather than a `for_user` query parameter, Autoland uses a read-only service token to:
1. Resolve the user's integer PK (`GET /api/v3/core/users/?username=<username>`),
2. List applications (`GET /api/v3/core/applications/?superuser_full_list=true&only_with_launch_url=true`), and
3. Evaluate policies per app via `GET /api/v3/core/applications/{slug}/check_access/?for_user=<pk>`.

Create a dedicated **Service account** in Authentik (`Directory -> Users -> Create Service Account`):
- **Username:** `autoland-reader`
- **Create group / Role:** Assign read-only RBAC permissions to view users and applications (`authentik_core.view_user`, `authentik_core.view_application`) plus application policy evaluation (`check_access`), or place the service account in a minimal read-only role.
- Copy the generated API token into `AUTOLAND_AUTHENTIK_API_TOKEN`.

---

## 4. Configure Ingress ForwardAuth & Zero-Trust Headers

Example annotations for **ingress-nginx** (note that Autoland strips/ignores untrusted proxy IPs fail-closed):

```yaml
ingress:
  enabled: true
  className: nginx
  host: "autoland.example.com"
  annotations:
    nginx.ingress.kubernetes.io/auth-url: "http://ak-outpost-autoland.authentik.svc.cluster.local:9000/outpost.goauthentik.io/auth/nginx"
    nginx.ingress.kubernetes.io/auth-signin: "https://autoland.example.com/outpost.goauthentik.io/start?rd=$escaped_request_uri"
    nginx.ingress.kubernetes.io/auth-response-headers: "Set-Cookie,X-authentik-username,X-authentik-groups,X-authentik-email,X-authentik-uid"
  tls:
    - secretName: autoland-tls
      hosts:
        - autoland.example.com
```

---

## 5. Configure Autoland Helm Values

```yaml
auth:
  mode: trusted-proxy
  adminGroups:
    - admins
    - autoland-admins
  existingSecret: "autoland-proxy-secrets"
  trustedProxy:
    # Restrict strictly to your Ingress Controller / Gateway pod CIDR
    trustedCidrs:
      - "10.42.0.0/16"
    sharedSecretHeader: "X-Autoland-Outpost-Secret"
    usernameHeader: "X-authentik-username"
    uidHeader: "X-authentik-uid"
    emailHeader: "X-authentik-email"
    groupsHeader: "X-authentik-groups"
    groupsSeparator: "|"

authentik:
  internalUrl: "http://authentik-server.authentik.svc.cluster.local:9000"
  publicUrl: "https://auth.example.com"
  catalogCacheTtlSecs: 60
  userAccessCacheTtlSecs: 30
  checkAccessConcurrency: 10
```

Create `autoland-proxy-secrets`:

```bash
kubectl create secret generic autoland-proxy-secrets -n autoland-system \
  --from-literal=AUTOLAND_AUTHENTIK_API_TOKEN="<authentik-service-account-token>" \
  --from-literal=AUTOLAND_PROXY_SHARED_SECRET="$(openssl rand -hex 32)"
```

> **Security Note:** Never leave `trustedCidrs` empty in production—`autoland-auth` fails closed with `401 Unauthorized` whenever peer `ConnectInfo` does not match an explicitly allowed CIDR.
