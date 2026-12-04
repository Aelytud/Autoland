pub mod cookie_chunks;
pub mod middleware;
pub mod oidc;
pub mod principal;
pub mod session;
pub mod trusted_proxy;

pub use cookie_chunks::{
    CookieOptions, MAX_COOKIE_CHUNK_BYTES, MAX_COOKIE_CHUNKS, chunked_set_cookie_headers,
    clear_chunked_cookie_headers, clear_chunked_cookies, read_chunked_cookies,
    write_chunked_cookies,
};
pub use middleware::{AuthUser, Authenticator, auth_middleware};
pub use oidc::{
    DynamicAdditionalClaims, OidcAuthenticator, extract_groups, principal_from_oidc_claims,
    sanitize_return_to,
};
pub use principal::{AuthError, AuthenticatedUser, OidcTokens, Principal};
pub use session::{OidcTransaction, SessionCipher, SessionPayload};
pub use trusted_proxy::TrustedProxyAuthenticator;
