use std::collections::BTreeMap;
use std::sync::Arc;

use autoland_config::OidcConfig;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::{Cookie, SameSite};
use chrono::Utc;
use openidconnect::core::{
    CoreAuthDisplay, CoreAuthPrompt, CoreAuthenticationFlow, CoreErrorResponseType,
    CoreGenderClaim, CoreJsonWebKey, CoreJweContentEncryptionAlgorithm, CoreJwsSigningAlgorithm,
    CoreProviderMetadata, CoreRevocableToken, CoreRevocationErrorResponse,
    CoreTokenIntrospectionResponse, CoreTokenType,
};
use openidconnect::{
    AdditionalClaims, AuthorizationCode, Client, ClientId, ClientSecret, CsrfToken,
    EmptyExtraTokenFields, EndpointMaybeSet, EndpointNotSet, EndpointSet, IdTokenClaims,
    IdTokenFields, IssuerUrl, Nonce, OAuth2TokenResponse, PkceCodeChallenge, PkceCodeVerifier,
    RedirectUrl, RefreshToken, Scope, StandardErrorResponse, StandardTokenResponse, TokenResponse,
    UserInfoClaims,
};
use serde::{Deserialize, Serialize};
use subtle::ConstantTimeEq;
use tokio::sync::OnceCell;
use tracing::warn;
use url::Url;

use crate::cookie_chunks::{
    CookieOptions, clear_chunked_cookies, read_chunked_cookies, write_chunked_cookies,
};
use crate::principal::{AuthError, OidcTokens, Principal};
use crate::session::{OidcTransaction, SessionCipher, SessionPayload};

const OIDC_TX_COOKIE: &str = "autoland_oidc_tx";
const OIDC_TX_TTL_SECS: i64 = 600;
const DEFAULT_TOKEN_TTL_SECS: i64 = 300;

/// Captures arbitrary OIDC JSON claims (such as `groups`) alongside standard OIDC claims.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DynamicAdditionalClaims(pub BTreeMap<String, serde_json::Value>);

impl AdditionalClaims for DynamicAdditionalClaims {}

pub type AutolandIdTokenFields = IdTokenFields<
    DynamicAdditionalClaims,
    EmptyExtraTokenFields,
    CoreGenderClaim,
    CoreJweContentEncryptionAlgorithm,
    CoreJwsSigningAlgorithm,
>;

pub type AutolandTokenResponse = StandardTokenResponse<AutolandIdTokenFields, CoreTokenType>;

pub type AutolandOidcClient = Client<
    DynamicAdditionalClaims,
    CoreAuthDisplay,
    CoreGenderClaim,
    CoreJweContentEncryptionAlgorithm,
    CoreJsonWebKey,
    CoreAuthPrompt,
    StandardErrorResponse<CoreErrorResponseType>,
    AutolandTokenResponse,
    CoreTokenIntrospectionResponse,
    CoreRevocableToken,
    CoreRevocationErrorResponse,
    EndpointSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointNotSet,
    EndpointMaybeSet,
    EndpointMaybeSet,
>;

/// Native OpenID Connect Authorization Code + PKCE authenticator with `goauthentik.io/api` token support.
#[derive(Clone)]
pub struct OidcAuthenticator {
    inner: Arc<OidcInner>,
}

struct OidcInner {
    config: OidcConfig,
    public_url: Option<String>,
    admin_groups: Vec<String>,
    cipher: SessionCipher,
    cookie_opts: CookieOptions,
    session_ttl_secs: u64,
    token_refresh_skew_secs: u64,
    http_client: openidconnect::reqwest::Client,
    client: OnceCell<AutolandOidcClient>,
}

impl OidcAuthenticator {
    /// Validates OIDC configuration and prepares a lazily-discovering OIDC client.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        config: OidcConfig,
        public_url: Option<String>,
        admin_groups: Vec<String>,
        cipher: SessionCipher,
        session_cookie_name: String,
        session_ttl_secs: u64,
        token_refresh_skew_secs: u64,
        cookie_secure: bool,
        cookie_domain: Option<String>,
    ) -> Result<Self, AuthError> {
        if config.issuer_url.trim().is_empty() {
            return Err(AuthError::InvalidConfiguration(
                "auth.oidc.issuerUrl must not be empty".to_string(),
            ));
        }
        if config.client_id.trim().is_empty() {
            return Err(AuthError::InvalidConfiguration(
                "auth.oidc.clientId must not be empty".to_string(),
            ));
        }
        if config.redirect_url.trim().is_empty() {
            return Err(AuthError::InvalidConfiguration(
                "auth.oidc.redirectUrl must not be empty".to_string(),
            ));
        }

        IssuerUrl::new(config.issuer_url.clone()).map_err(|e| {
            AuthError::InvalidConfiguration(format!("invalid auth.oidc.issuerUrl: {e}"))
        })?;
        RedirectUrl::new(config.redirect_url.clone()).map_err(|e| {
            AuthError::InvalidConfiguration(format!("invalid auth.oidc.redirectUrl: {e}"))
        })?;

        let http_client = openidconnect::reqwest::ClientBuilder::new()
            .redirect(openidconnect::reqwest::redirect::Policy::none())
            .build()
            .map_err(|e| AuthError::Oidc(format!("failed to build OIDC HTTP client: {e}")))?;

        let cookie_opts = CookieOptions {
            name: session_cookie_name,
            path: "/".to_string(),
            domain: cookie_domain,
            secure: cookie_secure,
            max_age_secs: Some(session_ttl_secs as i64),
        };

        Ok(Self {
            inner: Arc::new(OidcInner {
                config,
                public_url,
                admin_groups,
                cipher,
                cookie_opts,
                session_ttl_secs,
                token_refresh_skew_secs,
                http_client,
                client: OnceCell::new(),
            }),
        })
    }

    #[must_use]
    pub fn cookie_options(&self) -> &CookieOptions {
        &self.inner.cookie_opts
    }

    #[must_use]
    pub fn cipher(&self) -> &SessionCipher {
        &self.inner.cipher
    }

    async fn client(&self) -> Result<&AutolandOidcClient, AuthError> {
        self.inner
            .client
            .get_or_try_init(|| async {
                let issuer = IssuerUrl::new(self.inner.config.issuer_url.clone()).map_err(|e| {
                    AuthError::InvalidConfiguration(format!("invalid issuerUrl: {e}"))
                })?;
                let metadata =
                    CoreProviderMetadata::discover_async(issuer, &self.inner.http_client)
                        .await
                        .map_err(|e| AuthError::Oidc(format!("OIDC discovery failed: {e}")))?;

                let redirect =
                    RedirectUrl::new(self.inner.config.redirect_url.clone()).map_err(|e| {
                        AuthError::InvalidConfiguration(format!("invalid redirectUrl: {e}"))
                    })?;

                let client = AutolandOidcClient::from_provider_metadata(
                    metadata,
                    ClientId::new(self.inner.config.client_id.clone()),
                    self.inner
                        .config
                        .client_secret
                        .as_ref()
                        .filter(|s| !s.is_empty())
                        .cloned()
                        .map(ClientSecret::new),
                )
                .set_redirect_uri(redirect);

                Ok(client)
            })
            .await
    }

    /// Reads and decrypts the chunked session cookie into a [`SessionPayload`].
    pub fn open_session_from_jar(&self, jar: &CookieJar) -> Result<SessionPayload, AuthError> {
        let token = read_chunked_cookies(jar, &self.inner.cookie_opts.name)
            .ok_or_else(|| AuthError::Unauthenticated("missing session cookie".to_string()))?;
        self.inner.cipher.open_session(&token)
    }

    /// Refreshes the stored OIDC access token transparently if it is near expiry.
    ///
    /// Returns `Ok(Some((updated_payload, sealed_cookie_value)))` when refreshed,
    /// `Ok(None)` when current tokens are still valid, or `Err(Unauthenticated)` if expired without refresh.
    pub async fn refresh_session_if_needed(
        &self,
        payload: &SessionPayload,
    ) -> Result<Option<(SessionPayload, String)>, AuthError> {
        let Some(ref tokens) = payload.oidc_tokens else {
            return Ok(None);
        };

        let now = Utc::now().timestamp();
        let refresh_at = now + self.inner.token_refresh_skew_secs as i64;
        if tokens.expires_at > refresh_at {
            return Ok(None);
        }

        let Some(ref refresh_token_raw) = tokens.refresh_token else {
            if tokens.expires_at <= now {
                return Err(AuthError::Unauthenticated(
                    "OIDC access token expired and no refresh token is available".to_string(),
                ));
            }
            return Ok(None);
        };

        let client = self.client().await?;
        let refresh_token = RefreshToken::new(refresh_token_raw.clone());
        let refresh_req = client
            .exchange_refresh_token(&refresh_token)
            .map_err(|e| AuthError::Oidc(format!("OIDC token endpoint unavailable: {e}")))?;

        let response = refresh_req
            .request_async(&self.inner.http_client)
            .await
            .map_err(|e| AuthError::Unauthenticated(format!("OIDC token refresh failed: {e}")))?;

        let ttl = response
            .expires_in()
            .map(|d| d.as_secs() as i64)
            .unwrap_or(DEFAULT_TOKEN_TTL_SECS);
        let new_tokens = OidcTokens {
            access_token: response.access_token().secret().clone(),
            refresh_token: response
                .refresh_token()
                .map(|r| r.secret().clone())
                .or_else(|| Some(refresh_token_raw.clone())),
            expires_at: Utc::now().timestamp() + ttl,
        };

        let updated_payload = SessionPayload {
            principal: payload.principal.clone(),
            oidc_tokens: Some(new_tokens.clone()),
            expires_at: Utc::now().timestamp() + self.inner.session_ttl_secs as i64,
        };
        let sealed = self.inner.cipher.seal_json(&updated_payload)?;
        Ok(Some((updated_payload, sealed)))
    }

    /// Validates `Origin` or `Referer` against configured portal origin to prevent logout CSRF.
    pub fn validate_logout_origin(&self, headers: &HeaderMap) -> Result<(), AuthError> {
        let expected_origin = self.expected_origin(headers);

        if let Some(origin) = headers.get("origin").and_then(|v| v.to_str().ok()) {
            let parsed = Url::parse(origin)
                .map_err(|_| AuthError::Forbidden("invalid Origin header".to_string()))?;
            let origin_str = origin_key(&parsed);
            if let Some(ref expected) = expected_origin
                && origin_str != *expected
            {
                return Err(AuthError::Forbidden(format!(
                    "cross-origin logout rejected (origin '{origin_str}' != '{expected}')"
                )));
            }
            return Ok(());
        }

        if let Some(referer) = headers.get("referer").and_then(|v| v.to_str().ok()) {
            let parsed = Url::parse(referer)
                .map_err(|_| AuthError::Forbidden("invalid Referer header".to_string()))?;
            let referer_str = origin_key(&parsed);
            if let Some(ref expected) = expected_origin
                && referer_str != *expected
            {
                return Err(AuthError::Forbidden(format!(
                    "cross-origin logout rejected (referer '{referer_str}' != '{expected}')"
                )));
            }
            return Ok(());
        }

        Err(AuthError::Forbidden(
            "missing Origin or Referer header on logout".to_string(),
        ))
    }

    fn expected_origin(&self, headers: &HeaderMap) -> Option<String> {
        if let Some(ref public_url) = self.inner.public_url
            && let Ok(url) = Url::parse(public_url)
        {
            return Some(origin_key(&url));
        }
        if let Ok(url) = Url::parse(&self.inner.config.redirect_url) {
            return Some(origin_key(&url));
        }
        headers
            .get("host")
            .and_then(|v| v.to_str().ok())
            .map(|h| format!("https://{}", h.trim().to_ascii_lowercase()))
    }

    /// Returns the Axum router providing `/auth/login`, `/auth/callback`, and `/auth/logout`.
    pub fn router(&self) -> Router {
        Router::new()
            .route("/auth/login", get(login_handler))
            .route("/auth/callback", get(callback_handler))
            .route("/auth/logout", post(logout_handler))
            .with_state(self.clone())
    }
}

#[derive(Deserialize)]
struct LoginQuery {
    return_to: Option<String>,
}

#[derive(Deserialize)]
struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
    error_description: Option<String>,
}

async fn login_handler(
    State(auth): State<OidcAuthenticator>,
    jar: CookieJar,
    Query(query): Query<LoginQuery>,
) -> Result<(CookieJar, Response), AuthError> {
    let client = auth.client().await?;
    let (pkce_challenge, pkce_verifier) = PkceCodeChallenge::new_random_sha256();

    let mut req = client.authorize_url(
        CoreAuthenticationFlow::AuthorizationCode,
        CsrfToken::new_random,
        Nonce::new_random,
    );
    for scope in &auth.inner.config.scopes {
        if scope != "openid" {
            req = req.add_scope(Scope::new(scope.clone()));
        }
    }
    let (auth_url, csrf_token, nonce) = req.set_pkce_challenge(pkce_challenge).url();

    let return_to = sanitize_return_to(
        query.return_to.as_deref(),
        &auth.inner.config.post_login_redirect,
    );
    let tx = OidcTransaction {
        state: csrf_token.secret().clone(),
        nonce: nonce.secret().clone(),
        pkce_verifier: pkce_verifier.secret().clone(),
        return_to,
        expires_at: Utc::now().timestamp() + OIDC_TX_TTL_SECS,
    };
    let sealed_tx = auth.inner.cipher.seal_json(&tx)?;

    let mut tx_cookie = Cookie::new(OIDC_TX_COOKIE, sealed_tx);
    tx_cookie.set_http_only(true);
    tx_cookie.set_secure(auth.inner.cookie_opts.secure);
    tx_cookie.set_same_site(SameSite::Lax);
    tx_cookie.set_path("/auth");

    Ok((
        jar.add(tx_cookie),
        Redirect::temporary(auth_url.as_str()).into_response(),
    ))
}

async fn callback_handler(
    State(auth): State<OidcAuthenticator>,
    jar: CookieJar,
    Query(query): Query<CallbackQuery>,
) -> Result<(CookieJar, Response), AuthError> {
    if let Some(err) = query.error {
        let desc = query.error_description.unwrap_or_default();
        return Err(AuthError::Unauthenticated(format!(
            "OIDC provider returned error '{err}': {desc}"
        )));
    }

    let code = query
        .code
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AuthError::Unauthenticated("missing OIDC authorization code".to_string()))?;
    let state = query
        .state
        .filter(|s| !s.is_empty())
        .ok_or_else(|| AuthError::Unauthenticated("missing OIDC state".to_string()))?;

    let tx_cookie = jar
        .get(OIDC_TX_COOKIE)
        .ok_or_else(|| AuthError::Unauthenticated("missing OIDC transaction cookie".to_string()))?;
    let tx: OidcTransaction = auth.inner.cipher.open_json(tx_cookie.value())?;
    if tx.expires_at <= Utc::now().timestamp() {
        return Err(AuthError::Unauthenticated(
            "OIDC login transaction expired".to_string(),
        ));
    }
    let state_ok: bool = state.as_bytes().ct_eq(tx.state.as_bytes()).into();
    if !state_ok {
        return Err(AuthError::Unauthenticated(
            "OIDC state mismatch".to_string(),
        ));
    }

    let client = auth.client().await?;
    let token_request = client
        .exchange_code(AuthorizationCode::new(code))
        .map_err(|e| AuthError::Oidc(format!("OIDC token endpoint unavailable: {e}")))?;

    let token_response = token_request
        .set_pkce_verifier(PkceCodeVerifier::new(tx.pkce_verifier))
        .request_async(&auth.inner.http_client)
        .await
        .map_err(|e| AuthError::Oidc(format!("OIDC code exchange failed: {e}")))?;

    let id_token = token_response
        .id_token()
        .ok_or_else(|| AuthError::Oidc("OIDC response did not include an id_token".to_string()))?;

    let expected_nonce = Nonce::new(tx.nonce);
    let claims = id_token
        .claims(&client.id_token_verifier(), &expected_nonce)
        .map_err(|e| AuthError::Unauthenticated(format!("ID token verification failed: {e}")))?;

    let mut extra_claims = &claims.additional_claims().0;
    let mut user_info_claims: Option<UserInfoClaims<DynamicAdditionalClaims, CoreGenderClaim>> =
        None;
    if !extra_claims.contains_key(&auth.inner.config.groups_claim)
        && client.user_info_url().is_some()
        && let Ok(req) = client.user_info(
            token_response.access_token().clone(),
            Some(claims.subject().clone()),
        )
    {
        match req.request_async(&auth.inner.http_client).await {
            Ok(info) => {
                user_info_claims = Some(info);
            }
            Err(err) => {
                warn!(error = %err, "OIDC userinfo lookup failed; continuing with ID token claims");
            }
        }
    }
    if let Some(ref info) = user_info_claims {
        extra_claims = &info.additional_claims().0;
    }

    let principal = principal_from_oidc_claims(
        claims,
        extra_claims,
        &auth.inner.config.groups_claim,
        &auth.inner.admin_groups,
    );

    let access_ttl = token_response
        .expires_in()
        .map(|d| d.as_secs() as i64)
        .unwrap_or(DEFAULT_TOKEN_TTL_SECS);
    let oidc_tokens = OidcTokens {
        access_token: token_response.access_token().secret().clone(),
        refresh_token: token_response.refresh_token().map(|r| r.secret().clone()),
        expires_at: Utc::now().timestamp() + access_ttl,
    };

    let sealed_session = auth.inner.cipher.seal_session(
        &principal,
        Some(&oidc_tokens),
        auth.inner.session_ttl_secs,
    )?;

    let mut clear_tx = Cookie::new(OIDC_TX_COOKIE, "");
    clear_tx.set_path("/auth");
    clear_tx.make_removal();

    let jar = jar.remove(clear_tx);
    let jar = write_chunked_cookies(jar, &auth.inner.cookie_opts, &sealed_session)?;
    Ok((jar, Redirect::temporary(&tx.return_to).into_response()))
}

async fn logout_handler(
    State(auth): State<OidcAuthenticator>,
    headers: HeaderMap,
    jar: CookieJar,
) -> Result<(CookieJar, Response), AuthError> {
    auth.validate_logout_origin(&headers)?;
    let jar = clear_chunked_cookies(jar, &auth.inner.cookie_opts);

    Ok((
        jar,
        (
            StatusCode::OK,
            Json(serde_json::json!({
                "loggedOut": true,
                "endSessionUrl": auth.inner.config.end_session_url,
            })),
        )
            .into_response(),
    ))
}

fn origin_key(url: &Url) -> String {
    let scheme = url.scheme().to_ascii_lowercase();
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    match url.port() {
        Some(port) => format!("{scheme}://{host}:{port}"),
        None => format!("{scheme}://{host}"),
    }
}

/// Extracts a [`Principal`] from verified OIDC ID token claims and optional supplemental claims.
#[must_use]
pub fn principal_from_oidc_claims(
    id_claims: &IdTokenClaims<DynamicAdditionalClaims, CoreGenderClaim>,
    group_source_claims: &BTreeMap<String, serde_json::Value>,
    groups_claim_name: &str,
    admin_groups: &[String],
) -> Principal {
    let uid = id_claims.subject().as_str().to_string();
    let email = id_claims.email().map(|e| e.as_str().to_string());
    let username = id_claims
        .preferred_username()
        .map(|u| u.as_str().to_string())
        .or_else(|| email.clone())
        .unwrap_or_else(|| uid.clone());

    let mut groups = extract_groups(group_source_claims, groups_claim_name);
    if groups.is_empty() {
        groups = extract_groups(&id_claims.additional_claims().0, groups_claim_name);
    }

    let is_admin = groups.iter().any(|g| admin_groups.iter().any(|ag| ag == g));

    Principal {
        uid,
        username,
        email,
        groups,
        is_admin,
    }
}

/// Extracts string group names from a JSON claims map (supporting array of strings or delimited string).
#[must_use]
pub fn extract_groups(
    claims: &BTreeMap<String, serde_json::Value>,
    claim_name: &str,
) -> Vec<String> {
    match claims.get(claim_name) {
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect(),
        Some(serde_json::Value::String(raw)) => raw
            .split(['|', ','])
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .collect(),
        _ => Vec::new(),
    }
}

/// Ensures `return_to` stays on the local origin to prevent open redirects.
#[must_use]
pub fn sanitize_return_to(raw: Option<&str>, fallback: &str) -> String {
    match raw.map(str::trim) {
        Some(path)
            if path.starts_with('/')
                && !path.starts_with("//")
                && !path.contains('\r')
                && !path.contains('\n') =>
        {
            path.to_string()
        }
        _ => fallback.to_string(),
    }
}
