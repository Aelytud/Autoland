use std::net::{IpAddr, SocketAddr};

use autoland_config::{AppConfig, AuthConfig, AuthMode};
use axum::Json;
use axum::extract::{ConnectInfo, FromRef, FromRequestParts, Request, State};
use axum::http::HeaderMap;
use axum::http::header::SET_COOKIE;
use axum::http::request::Parts;
use axum::middleware::Next;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Router, http::StatusCode};
use axum_extra::extract::CookieJar;

use crate::cookie_chunks::{chunked_set_cookie_headers, clear_chunked_cookie_headers};
use crate::oidc::OidcAuthenticator;
use crate::principal::{AuthError, AuthenticatedUser, Principal};
use crate::session::SessionCipher;
use crate::trusted_proxy::TrustedProxyAuthenticator;

/// Unified authenticator supporting Native OIDC (`goauthentik.io/api`), Trusted Proxy, and Dev modes.
#[derive(Clone)]
pub struct Authenticator {
    mode: AuthMode,
    admin_groups: Vec<String>,
    dev_user: Option<Principal>,
    trusted_proxy: Option<TrustedProxyAuthenticator>,
    oidc: Option<OidcAuthenticator>,
}

impl Authenticator {
    /// Builds an [`Authenticator`] from the top-level [`AppConfig`].
    pub fn from_app_config(cfg: &AppConfig) -> Result<Self, AuthError> {
        Self::from_config(&cfg.auth, cfg.server.public_url.clone())
    }

    /// Builds an [`Authenticator`] from an [`AuthConfig`] and optional public portal URL.
    pub fn from_config(config: &AuthConfig, public_url: Option<String>) -> Result<Self, AuthError> {
        match config.mode {
            AuthMode::TrustedProxy => {
                let tp = TrustedProxyAuthenticator::new(config.trusted_proxy.clone())?;
                Ok(Self {
                    mode: AuthMode::TrustedProxy,
                    admin_groups: config.admin_groups.clone(),
                    dev_user: None,
                    trusted_proxy: Some(tp),
                    oidc: None,
                })
            }
            AuthMode::Oidc => {
                let secret = config
                    .session_secret
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| {
                        AuthError::InvalidConfiguration(
                            "auth.sessionSecret (or AUTOLAND_SESSION_SECRET) is required in oidc mode"
                                .to_string(),
                        )
                    })?;
                let cipher = SessionCipher::from_secret(secret)?;
                let oidc = OidcAuthenticator::new(
                    config.oidc.clone(),
                    public_url,
                    config.admin_groups.clone(),
                    cipher,
                    config.session_cookie_name.clone(),
                    config.session_ttl_secs,
                    config.token_refresh_skew_secs,
                    config.cookie_secure,
                    config.cookie_domain.clone(),
                )?;
                Ok(Self {
                    mode: AuthMode::Oidc,
                    admin_groups: config.admin_groups.clone(),
                    dev_user: None,
                    trusted_proxy: None,
                    oidc: Some(oidc),
                })
            }
            AuthMode::Dev => {
                let groups = config.dev.groups.clone();
                let is_admin = groups
                    .iter()
                    .any(|g| config.admin_groups.iter().any(|ag| ag == g));
                let dev_user = Principal {
                    uid: config.dev.uid.clone(),
                    username: config.dev.username.clone(),
                    email: config.dev.email.clone(),
                    groups,
                    is_admin,
                };
                Ok(Self {
                    mode: AuthMode::Dev,
                    admin_groups: config.admin_groups.clone(),
                    dev_user: Some(dev_user),
                    trusted_proxy: None,
                    oidc: None,
                })
            }
        }
    }

    #[must_use]
    pub fn mode(&self) -> AuthMode {
        self.mode
    }

    /// Returns the `/auth/*` router for the active authentication mode.
    pub fn auth_router(&self) -> Router {
        if let Some(ref oidc) = self.oidc {
            oidc.router()
        } else {
            Router::new()
                .route("/auth/login", get(|| async { Redirect::temporary("/") }))
                .route("/auth/callback", get(|| async { Redirect::temporary("/") }))
                .route(
                    "/auth/logout",
                    post(|| async {
                        (
                            StatusCode::OK,
                            Json(serde_json::json!({ "loggedOut": true })),
                        )
                    }),
                )
        }
    }

    /// Authenticates raw peer IP + request headers (non-refreshing convenience helper).
    pub fn authenticate_headers(
        &self,
        peer_ip: Option<IpAddr>,
        headers: &HeaderMap,
    ) -> Result<AuthenticatedUser, AuthError> {
        match self.mode {
            AuthMode::Dev => {
                let principal = self.dev_user.clone().ok_or_else(|| {
                    AuthError::InvalidConfiguration("dev principal not configured".to_string())
                })?;
                Ok(AuthenticatedUser {
                    principal,
                    oidc_tokens: None,
                    auth_mode: AuthMode::Dev,
                })
            }
            AuthMode::TrustedProxy => {
                let tp = self.trusted_proxy.as_ref().ok_or_else(|| {
                    AuthError::InvalidConfiguration("trusted proxy not configured".to_string())
                })?;
                let principal = tp.authenticate(peer_ip, headers, &self.admin_groups)?;
                Ok(AuthenticatedUser {
                    principal,
                    oidc_tokens: None,
                    auth_mode: AuthMode::TrustedProxy,
                })
            }
            AuthMode::Oidc => {
                let oidc = self.oidc.as_ref().ok_or_else(|| {
                    AuthError::InvalidConfiguration("oidc not configured".to_string())
                })?;
                let jar = CookieJar::from_headers(headers);
                let payload = oidc.open_session_from_jar(&jar)?;
                Ok(AuthenticatedUser {
                    principal: payload.principal,
                    oidc_tokens: payload.oidc_tokens,
                    auth_mode: AuthMode::Oidc,
                })
            }
        }
    }

    /// Authenticates an incoming request and transparently refreshes OIDC tokens when near expiry.
    ///
    /// Returns `(AuthenticatedUser, refreshed_cookie_headers)`.
    pub async fn authenticate_and_refresh(
        &self,
        peer_ip: Option<IpAddr>,
        headers: &HeaderMap,
    ) -> Result<(AuthenticatedUser, Vec<axum::http::HeaderValue>), AuthError> {
        if self.mode != AuthMode::Oidc {
            let user = self.authenticate_headers(peer_ip, headers)?;
            return Ok((user, Vec::new()));
        }

        let oidc = self
            .oidc
            .as_ref()
            .ok_or_else(|| AuthError::InvalidConfiguration("oidc not configured".to_string()))?;
        let jar = CookieJar::from_headers(headers);
        let payload = oidc.open_session_from_jar(&jar)?;

        match oidc.refresh_session_if_needed(&payload).await? {
            Some((updated_payload, sealed_cookie)) => {
                let set_cookies =
                    chunked_set_cookie_headers(oidc.cookie_options(), &sealed_cookie)?;
                let user = AuthenticatedUser {
                    principal: updated_payload.principal,
                    oidc_tokens: updated_payload.oidc_tokens,
                    auth_mode: AuthMode::Oidc,
                };
                Ok((user, set_cookies))
            }
            None => Ok((
                AuthenticatedUser {
                    principal: payload.principal,
                    oidc_tokens: payload.oidc_tokens,
                    auth_mode: AuthMode::Oidc,
                },
                Vec::new(),
            )),
        }
    }
}

/// Axum middleware that enforces authentication, refreshes expiring OIDC tokens, and attaches [`AuthenticatedUser`].
pub async fn auth_middleware(
    State(auth): State<Authenticator>,
    mut req: Request,
    next: Next,
) -> Response {
    let peer_ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0.ip());

    match auth.authenticate_and_refresh(peer_ip, req.headers()).await {
        Ok((user, refreshed_cookies)) => {
            req.extensions_mut().insert(user);
            let mut resp = next.run(req).await;
            for header_val in refreshed_cookies {
                resp.headers_mut().append(SET_COOKIE, header_val);
            }
            resp
        }
        Err(err) => {
            let should_clear = matches!(err, AuthError::Crypto(_) | AuthError::Unauthenticated(_))
                && auth.oidc.as_ref().is_some_and(|oidc| {
                    let jar = CookieJar::from_headers(req.headers());
                    jar.get(&oidc.cookie_options().name).is_some()
                });
            let clear_headers = if should_clear {
                auth.oidc
                    .as_ref()
                    .map(|oidc| clear_chunked_cookie_headers(oidc.cookie_options()))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            let mut resp = err.into_response();
            for clear_hdr in clear_headers {
                resp.headers_mut().append(SET_COOKIE, clear_hdr);
            }
            resp
        }
    }
}

/// Axum extractor retrieving [`AuthenticatedUser`] inserted by [`auth_middleware`] (or resolving directly).
#[derive(Debug, Clone)]
pub struct AuthUser(pub AuthenticatedUser);

impl<S> FromRequestParts<S> for AuthUser
where
    S: Send + Sync,
    Authenticator: FromRef<S>,
{
    type Rejection = AuthError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        if let Some(user) = parts.extensions.get::<AuthenticatedUser>() {
            return Ok(Self(user.clone()));
        }
        let auth = Authenticator::from_ref(state);
        let peer_ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ci| ci.0.ip());
        let (user, _) = auth
            .authenticate_and_refresh(peer_ip, &parts.headers)
            .await?;
        Ok(Self(user))
    }
}
