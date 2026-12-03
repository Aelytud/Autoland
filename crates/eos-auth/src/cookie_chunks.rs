use axum::http::HeaderValue;
use axum_extra::extract::CookieJar;
use axum_extra::extract::cookie::{Cookie, SameSite};
use time::Duration;

use crate::principal::AuthError;

/// Conservative per-cookie payload chunk budget (leaves room for name, attributes, and browser limits).
pub const MAX_COOKIE_CHUNK_BYTES: usize = 3800;
/// Maximum number of cookie chunks allowed for a single session.
pub const MAX_COOKIE_CHUNKS: usize = 16;

const SINGLE_PREFIX: &str = "v1.";
const CHUNK_META_PREFIX: &str = "chunked.";

/// Attributes applied consistently across all session cookies and chunks.
#[derive(Debug, Clone)]
pub struct CookieOptions {
    pub name: String,
    pub path: String,
    pub domain: Option<String>,
    pub secure: bool,
    pub max_age_secs: Option<i64>,
}

impl CookieOptions {
    fn build_cookie(
        &self,
        name: String,
        value: String,
        max_age_secs: Option<i64>,
    ) -> Cookie<'static> {
        let mut cookie = Cookie::new(name, value);
        cookie.set_http_only(true);
        cookie.set_secure(self.secure);
        cookie.set_same_site(SameSite::Lax);
        cookie.set_path(self.path.clone());
        if let Some(ref domain) = self.domain
            && !domain.is_empty()
        {
            cookie.set_domain(domain.clone());
        }
        if let Some(secs) = max_age_secs {
            cookie.set_max_age(Duration::seconds(secs));
        }
        cookie
    }

    fn build_removal(&self, name: String) -> Cookie<'static> {
        let mut cookie = self.build_cookie(name, String::new(), Some(0));
        cookie.make_removal();
        cookie
    }
}

/// Encodes `value` into single or chunked cookies added to `jar`.
pub fn write_chunked_cookies(
    mut jar: CookieJar,
    opts: &CookieOptions,
    value: &str,
) -> Result<CookieJar, AuthError> {
    let cookies = build_chunked_cookies(opts, value)?;
    for cookie in cookies {
        jar = jar.add(cookie);
    }
    Ok(jar)
}

/// Produces `Set-Cookie` header values for updating a chunked session outside `CookieJar`.
pub fn chunked_set_cookie_headers(
    opts: &CookieOptions,
    value: &str,
) -> Result<Vec<HeaderValue>, AuthError> {
    let cookies = build_chunked_cookies(opts, value)?;
    cookies
        .into_iter()
        .map(|c| {
            HeaderValue::from_str(&c.encoded().to_string())
                .map_err(|e| AuthError::Crypto(format!("invalid Set-Cookie header: {e}")))
        })
        .collect()
}

/// Produces `Set-Cookie` removal header values for clearing all chunks.
#[must_use]
pub fn clear_chunked_cookie_headers(opts: &CookieOptions) -> Vec<HeaderValue> {
    let mut headers = Vec::with_capacity(1 + MAX_COOKIE_CHUNKS);
    for idx in -1..(MAX_COOKIE_CHUNKS as isize) {
        let name = if idx < 0 {
            opts.name.clone()
        } else {
            format!("{}.{idx}", opts.name)
        };
        let cookie = opts.build_removal(name);
        if let Ok(val) = HeaderValue::from_str(&cookie.encoded().to_string()) {
            headers.push(val);
        }
    }
    headers
}

/// Reads and reassembles a single or chunked cookie from `jar`.
#[must_use]
pub fn read_chunked_cookies(jar: &CookieJar, base_name: &str) -> Option<String> {
    let main = jar.get(base_name)?.value();
    if let Some(single) = main.strip_prefix(SINGLE_PREFIX) {
        return Some(single.to_string());
    }
    if let Some(count_str) = main.strip_prefix(CHUNK_META_PREFIX) {
        let count: usize = count_str.parse().ok()?;
        if count == 0 || count > MAX_COOKIE_CHUNKS {
            return None;
        }
        let mut combined = String::with_capacity(count * MAX_COOKIE_CHUNK_BYTES);
        for idx in 0..count {
            let chunk_name = format!("{base_name}.{idx}");
            let part = jar.get(&chunk_name)?.value();
            combined.push_str(part);
        }
        return Some(combined);
    }
    // Backwards-safe fallback if an unprefixed value exists
    if !main.is_empty() {
        return Some(main.to_string());
    }
    None
}

/// Removes the main cookie and all potential chunk cookies from `jar`.
pub fn clear_chunked_cookies(mut jar: CookieJar, opts: &CookieOptions) -> CookieJar {
    jar = jar.add(opts.build_removal(opts.name.clone()));
    for idx in 0..MAX_COOKIE_CHUNKS {
        jar = jar.add(opts.build_removal(format!("{}.{idx}", opts.name)));
    }
    jar
}

fn build_chunked_cookies(
    opts: &CookieOptions,
    value: &str,
) -> Result<Vec<Cookie<'static>>, AuthError> {
    if !value.is_ascii() {
        return Err(AuthError::Crypto(
            "session token must be ASCII before chunking".to_string(),
        ));
    }

    let mut out = Vec::new();
    if value.len() + SINGLE_PREFIX.len() <= MAX_COOKIE_CHUNK_BYTES {
        out.push(opts.build_cookie(
            opts.name.clone(),
            format!("{SINGLE_PREFIX}{value}"),
            opts.max_age_secs,
        ));
        for idx in 0..MAX_COOKIE_CHUNKS {
            out.push(opts.build_removal(format!("{}.{idx}", opts.name)));
        }
        return Ok(out);
    }

    let chunks: Vec<&str> = value
        .as_bytes()
        .chunks(MAX_COOKIE_CHUNK_BYTES)
        .map(|slice| {
            // Safe because `value.is_ascii()` was checked above.
            std::str::from_utf8(slice).unwrap_or_default()
        })
        .collect();

    if chunks.len() > MAX_COOKIE_CHUNKS {
        return Err(AuthError::Crypto(format!(
            "session cookie exceeds maximum chunk budget ({} > {MAX_COOKIE_CHUNKS})",
            chunks.len()
        )));
    }

    out.push(opts.build_cookie(
        opts.name.clone(),
        format!("{CHUNK_META_PREFIX}{}", chunks.len()),
        opts.max_age_secs,
    ));
    for (idx, chunk) in chunks.iter().enumerate() {
        out.push(opts.build_cookie(
            format!("{}.{idx}", opts.name),
            (*chunk).to_string(),
            opts.max_age_secs,
        ));
    }
    for idx in chunks.len()..MAX_COOKIE_CHUNKS {
        out.push(opts.build_removal(format!("{}.{idx}", opts.name)));
    }
    Ok(out)
}
