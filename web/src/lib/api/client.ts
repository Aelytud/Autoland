import { createApiClient } from "@aelytud/kronos-ui";

/** Redirects the browser to `/login` with a `return_to` parameter. */
export function redirectToLogin(): void {
  if (typeof window === "undefined") return;
  const { pathname, search } = window.location;
  if (pathname.startsWith("/login")) return;
  const returnTo = encodeURIComponent(pathname + search);
  window.location.assign(`/login?return_to=${returnTo}`);
}

/**
 * The one HTTP client of the app (problem+json errors, 401 → /login).
 */
export const api = createApiClient({
  onUnauthorized(err) {
    if (err.code === "authentik_credentials_required") {
      return;
    }
    redirectToLogin();
  },
});
