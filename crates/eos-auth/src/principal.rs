use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use eos_config::AuthMode;
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Authenticated user identity shared across all Eos authentication modes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Principal {
    pub uid: String,
    pub username: String,
    pub email: Option<String>,
    pub groups: Vec<String>,
    pub is_admin: bool,
}

/// OAuth2/OIDC tokens captured during Authentik login (kept exclusively in encrypted server-side cookies).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OidcTokens {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: i64,
}

/// Full authenticated request context attached to request extensions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthenticatedUser {
    pub principal: Principal,
    pub oidc_tokens: Option<OidcTokens>,
    pub auth_mode: AuthMode,
}

/// Authentication and authorization error mapped to HTTP status codes.
#[derive(Debug, Error)]
pub enum AuthError {
    #[error("unauthenticated: {0}")]
    Unauthenticated(String),
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("invalid auth configuration: {0}")]
    InvalidConfiguration(String),
    #[error("session crypto error: {0}")]
    Crypto(String),
    #[error("OIDC protocol error: {0}")]
    Oidc(String),
}

impl IntoResponse for AuthError {
    fn into_response(self) -> Response {
        let (status, code) = match &self {
            Self::Unauthenticated(_) => (StatusCode::UNAUTHORIZED, "unauthenticated"),
            Self::Forbidden(_) => (StatusCode::FORBIDDEN, "forbidden"),
            Self::InvalidConfiguration(_) => {
                (StatusCode::INTERNAL_SERVER_ERROR, "invalid_configuration")
            }
            Self::Crypto(_) => (StatusCode::UNAUTHORIZED, "invalid_session"),
            Self::Oidc(_) => (StatusCode::BAD_GATEWAY, "oidc_error"),
        };

        let body = serde_json::json!({
            "error": {
                "code": code,
                "message": self.to_string(),
            }
        });

        (status, Json(body)).into_response()
    }
}
