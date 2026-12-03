use std::io::{Read, Write};

use aes_gcm::aead::{Aead, Generate, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::Utc;
use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::principal::{AuthError, OidcTokens, Principal};

const NONCE_LEN: usize = 12;
const FORMAT_DEFLATE_JSON: u8 = 0x01;
const MAX_DECOMPRESSED_BYTES: u64 = 65_536;

/// Compressed, encrypted session payload stored in stateless `HttpOnly` browser cookies.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SessionPayload {
    pub principal: Principal,
    pub oidc_tokens: Option<OidcTokens>,
    pub expires_at: i64,
}

/// Transient encrypted OIDC authorization transaction stored across the login redirect.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OidcTransaction {
    pub state: String,
    pub nonce: String,
    pub pkce_verifier: String,
    pub return_to: String,
    pub expires_at: i64,
}

/// AES-256-GCM symmetric cipher with Deflate compression for compact, tamper-proof cookies.
#[derive(Clone)]
pub struct SessionCipher {
    key: Key<Aes256Gcm>,
}

impl SessionCipher {
    /// Derives a 256-bit AES-GCM key from an arbitrary non-empty secret string via SHA-256.
    pub fn from_secret(secret: &str) -> Result<Self, AuthError> {
        if secret.trim().is_empty() {
            return Err(AuthError::InvalidConfiguration(
                "session secret must not be empty".to_string(),
            ));
        }
        let digest = Sha256::digest(secret.as_bytes());
        let key = Key::<Aes256Gcm>::try_from(digest.as_slice())
            .map_err(|_| AuthError::InvalidConfiguration("invalid key length".to_string()))?;
        Ok(Self { key })
    }

    /// Generates a fresh random 256-bit session cipher (suitable for tests).
    #[must_use]
    pub fn random() -> Self {
        let key = Key::<Aes256Gcm>::generate();
        Self { key }
    }

    /// Compresses, serializes, and encrypts `value` into URL-safe base64 (`nonce || ciphertext`).
    pub fn seal_json<T: Serialize>(&self, value: &T) -> Result<String, AuthError> {
        let json = serde_json::to_vec(value).map_err(|e| AuthError::Crypto(e.to_string()))?;
        let mut encoder =
            DeflateEncoder::new(Vec::with_capacity(json.len()), Compression::default());
        encoder
            .write_all(&json)
            .map_err(|e| AuthError::Crypto(format!("compression failed: {e}")))?;
        let compressed = encoder
            .finish()
            .map_err(|e| AuthError::Crypto(format!("compression finish failed: {e}")))?;

        let mut plaintext = Vec::with_capacity(1 + compressed.len());
        plaintext.push(FORMAT_DEFLATE_JSON);
        plaintext.extend_from_slice(&compressed);

        let cipher = Aes256Gcm::new(&self.key);
        let nonce = Nonce::generate();
        let ciphertext = cipher
            .encrypt(&nonce, plaintext.as_slice())
            .map_err(|e| AuthError::Crypto(format!("encrypt failed: {e}")))?;

        let mut combined = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        combined.extend_from_slice(nonce.as_slice());
        combined.extend_from_slice(&ciphertext);
        Ok(URL_SAFE_NO_PAD.encode(combined))
    }

    /// Decrypts, decompresses (with size limit), and deserializes a sealed token.
    pub fn open_json<T: DeserializeOwned>(&self, token: &str) -> Result<T, AuthError> {
        let bytes = URL_SAFE_NO_PAD
            .decode(token)
            .map_err(|_| AuthError::Crypto("malformed session token encoding".to_string()))?;
        if bytes.len() <= NONCE_LEN + 1 {
            return Err(AuthError::Crypto("session token too short".to_string()));
        }

        let (nonce_bytes, ciphertext) = bytes.split_at(NONCE_LEN);
        let nonce = Nonce::try_from(nonce_bytes)
            .map_err(|_| AuthError::Crypto("invalid nonce length".to_string()))?;
        let cipher = Aes256Gcm::new(&self.key);
        let plaintext = cipher
            .decrypt(&nonce, ciphertext)
            .map_err(|_| AuthError::Crypto("invalid or tampered session token".to_string()))?;

        let (&version, compressed) = plaintext
            .split_first()
            .ok_or_else(|| AuthError::Crypto("empty session payload".to_string()))?;
        if version != FORMAT_DEFLATE_JSON {
            return Err(AuthError::Crypto(
                "unsupported session payload version".to_string(),
            ));
        }

        let decoder = DeflateDecoder::new(compressed);
        let mut decompressed = Vec::new();
        decoder
            .take(MAX_DECOMPRESSED_BYTES + 1)
            .read_to_end(&mut decompressed)
            .map_err(|_| AuthError::Crypto("corrupt compressed session payload".to_string()))?;
        if decompressed.len() as u64 > MAX_DECOMPRESSED_BYTES {
            return Err(AuthError::Crypto(
                "session payload exceeded decompression safety limit".to_string(),
            ));
        }

        serde_json::from_slice(&decompressed)
            .map_err(|_| AuthError::Crypto("corrupt session payload".to_string()))
    }

    /// Encrypts a full session payload with TTL in seconds.
    pub fn seal_session(
        &self,
        principal: &Principal,
        oidc_tokens: Option<&OidcTokens>,
        ttl_secs: u64,
    ) -> Result<String, AuthError> {
        let expires_at = Utc::now().timestamp() + ttl_secs as i64;
        self.seal_json(&SessionPayload {
            principal: principal.clone(),
            oidc_tokens: oidc_tokens.cloned(),
            expires_at,
        })
    }

    /// Decrypts a session token and checks session expiration against UTC time.
    pub fn open_session(&self, token: &str) -> Result<SessionPayload, AuthError> {
        let payload: SessionPayload = self.open_json(token)?;
        if payload.expires_at <= Utc::now().timestamp() {
            return Err(AuthError::Unauthenticated("session expired".to_string()));
        }
        Ok(payload)
    }
}
