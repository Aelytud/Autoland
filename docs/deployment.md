# Deployment

Autoland ships two images, `ghcr.io/aelytud/autoland` (API) and `ghcr.io/aelytud/autoland-web`
(SPA), plus the Helm chart `deploy/charts/autoland`. The chart follows the shared Kronos
structure described in
[KronosUI/docs/platform/delivery.md](https://github.com/Aelytud/KronosUI/blob/main/docs/platform/delivery.md).

## Helm

```bash
kubectl create namespace autoland
kubectl -n autoland create secret generic autoland-env \
  --from-literal=AUTOLAND_AUTH__SESSION__SECRET="$(openssl rand -base64 48)" \
  --from-literal=AUTOLAND_AUTH__OIDC__CLIENT_SECRET="<authentik client secret>"

helm upgrade --install autoland oci://ghcr.io/aelytud/charts/autoland -n autoland \
  --set secrets.existingSecret=autoland-env -f my-values.yaml
```

`my-values.yaml` holds the app config under `config:`. It uses the same snake_case keys as
`autoland.yaml`, see [configuration.md](configuration.md):

```yaml
config:
  server:
    public_url: https://autoland.example.com
    trusted_proxies: [10.42.0.0/16]
  auth:
    roles: { admin: [admins] }
    oidc:
      enabled: true
      issuer_url: https://auth.example.com/application/o/autoland/
      client_id: autoland-portal
      scopes: [openid, profile, email, groups, applications, offline_access]
      keep_tokens: true
  authentik:
    internal_url: http://authentik-server.authentik.svc.cluster.local:9000
    public_url: https://auth.example.com
ingress:
  enabled: true
  className: nginx
  host: autoland.example.com
```

Routing is the same for every Kronos app: `/api/` goes to the server on 8080 and `/` goes to the
web on 8080, on one host. The admin port 9090 serves `/healthz`, `/readyz` and `/metrics`; it is
used by the probes and the ServiceMonitor, never by the ingress.

## Authentik

The generic steps (OIDC provider, proxy outpost, group mapping) are in
[KronosUI/docs/platform/authentication.md](https://github.com/Aelytud/KronosUI/blob/main/docs/platform/authentication.md).
Autoland adds the following:

### OIDC (recommended)

- Create a scope mapping with the scope name **`applications`** and the expression below, and add
  it with `offline_access` to the provider's scopes next to `openid profile email groups`.
  Autoland reads the list from userinfo with the user's token, so it only shows what Authentik
  allows that user. No service account is needed.

  ```python
  from authentik.core.models import Application
  from authentik.core.api.applications import AppAccessWithoutBindings
  from authentik.policies.engine import ListPolicyEngine
  http = request.http_request
  if not http or not http.path.endswith("/userinfo/"):
      return {}
  engine = ListPolicyEngine(Application.objects.filter(meta_hide=False), request.user, http)
  engine.empty_result = AppAccessWithoutBindings.get()
  engine.build()
  return {"applications": [{
      "pk": str(app.pk),
      "name": app.name,
      "slug": app.slug,
      "group": app.group,
      "launch_url": app.get_launch_url(request.user),
      "open_in_new_tab": app.open_in_new_tab,
      "meta_icon": app.get_meta_icon,
      "meta_description": app.meta_description,
      "meta_publisher": app.meta_publisher,
  } for app in engine.result.order_by("name")]}
  ```

- Without the mapping, use the scope `goauthentik.io/api` instead: Autoland then calls
  `/api/v3/core/applications/`. The tokens it holds can do everything their users can do in
  Authentik, for an admin that is everything.
- Redirect URI: `https://autoland.example.com/api/v1/auth/oidc/callback`.
- Create the application with slug `autoland` and add it to `overrides.hidden_slugs`.

### Proxy outpost (forward auth)

- The proxy provider is in *Forward auth (single application)* mode for `https://autoland.example.com`.
- The ingress forwards `X-authentik-uid,X-authentik-username,X-authentik-name,X-authentik-email,X-authentik-groups`.
  `server.trusted_proxies` and `auth.forward_auth.trusted_proxies` must contain the ingress pod CIDR.
  Requests from any other peer are rejected (fail closed).
- Create a **read-only service account** (`autoland-reader`) with permission to view users and
  applications. Put its token in `AUTOLAND_AUTHENTIK__API_TOKEN`. Autoland uses it to resolve the
  user's pk and calls `check_access?for_user=<pk>` for each application.

ingress-nginx example:

```yaml
ingress:
  annotations:
    nginx.ingress.kubernetes.io/auth-url: http://ak-outpost-autoland.authentik.svc.cluster.local:9000/outpost.goauthentik.io/auth/nginx
    nginx.ingress.kubernetes.io/auth-signin: https://autoland.example.com/outpost.goauthentik.io/start?rd=$escaped_request_uri
    nginx.ingress.kubernetes.io/auth-response-headers: Set-Cookie,X-authentik-uid,X-authentik-username,X-authentik-name,X-authentik-email,X-authentik-groups
```

## Sessions

Sessions are stateless: an AES-256-GCM-encrypted, chunked `__Host-session` cookie. Every replica
must therefore use the same `AUTOLAND_AUTH__SESSION__SECRET`. No Redis and no database are
needed. Rotating the secret signs everyone out.
