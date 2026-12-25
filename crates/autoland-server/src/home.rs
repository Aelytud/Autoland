//! How each person set up their start page. The document belongs to the web app; the server keeps
//! it, so the page looks the same on every device. Pictures of their own are kept next to it.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use autoland_core::Config;
use dashmap::DashMap;
use kronos_auth::Principal;
use kronos_http::{ApiError, ApiResult};
use serde::Serialize;
use serde_json::Value;

/// Pictures are files of their own, so text and numbers are all there is.
const MAX_BYTES: usize = 512 * 1024;
const MAX_WIDGETS: usize = 100;
const MAX_DEPTH: usize = 10;
/// Fits into the body limit of the server.
const MAX_PICTURE_BYTES: usize = 1_800_000;
const MAX_PICTURES: usize = 40;
/// A picture that no page shows any more stays this long, so that undo still finds it.
const KEEP_UNUSED: Duration = Duration::from_hours(24);
/// As a file name, a subject becomes twice as long.
const MAX_SUBJECT_BYTES: usize = 120;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeResponse {
    /// `null` until the person changes something.
    pub home: Option<Value>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PictureResponse {
    pub id: String,
}

pub struct Picture {
    pub bytes: Vec<u8>,
    pub content_type: &'static str,
}

/// One file and one folder of pictures per person, or memory without a store path.
#[derive(Clone)]
pub struct HomeStore {
    dir: Option<PathBuf>,
    memory: Arc<DashMap<String, Vec<u8>>>,
    counter: Arc<AtomicU32>,
}

impl HomeStore {
    #[must_use]
    pub fn open(cfg: &Config) -> Self {
        Self {
            dir: cfg
                .rbac_store_path
                .as_ref()
                .map(|p| p.with_file_name("homes")),
            memory: Arc::default(),
            counter: Arc::default(),
        }
    }

    pub async fn load(&self, principal: &Principal) -> ApiResult<HomeResponse> {
        let key = file_key(&principal.subject)?;
        let home = self.read(&format!("{key}.json")).await?.and_then(|bytes| {
            serde_json::from_slice(&bytes)
                .map_err(|e| {
                    tracing::warn!(error = %e, "stored start page is damaged, using the default");
                })
                .ok()
        });
        Ok(HomeResponse { home })
    }

    pub async fn save(&self, principal: &Principal, home: &Value) -> ApiResult<()> {
        validate(home)?;
        let key = file_key(&principal.subject)?;
        let payload = serde_json::to_vec(home).map_err(failed)?;
        if payload.len() > MAX_BYTES {
            return Err(ApiError::bad_request(
                "The start page is too large. Shorten the notes or remove a widget.",
            ));
        }
        self.write(format!("{key}.json"), payload.clone()).await?;
        self.forget_unused(&key, String::from_utf8_lossy(&payload).into_owned())
            .await;
        Ok(())
    }

    pub async fn add_picture(
        &self,
        principal: &Principal,
        bytes: Vec<u8>,
    ) -> ApiResult<PictureResponse> {
        let key = file_key(&principal.subject)?;
        if bytes.len() > MAX_PICTURE_BYTES {
            return Err(ApiError::bad_request("The picture is too large."));
        }
        if content_type(&bytes).is_none() {
            return Err(ApiError::bad_request(
                "Only JPEG, PNG and WebP pictures can be kept.",
            ));
        }
        if self.pictures(&key).await.len() >= MAX_PICTURES {
            return Err(ApiError::conflict(format!(
                "You can keep {MAX_PICTURES} pictures. Remove one from your page and try again tomorrow."
            )));
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let n = self.counter.fetch_add(1, Ordering::Relaxed);
        let id = format!("{:x}-{n:x}", now.as_nanos());
        self.write(format!("{key}/{id}"), bytes).await?;
        Ok(PictureResponse { id })
    }

    /// Only ever one of the person's own.
    pub async fn picture(&self, principal: &Principal, id: &str) -> ApiResult<Picture> {
        let gone = || ApiError::not_found("no such picture");
        let is_id =
            (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-');
        if !is_id {
            return Err(gone());
        }
        let key = file_key(&principal.subject)?;
        let bytes = self.read(&format!("{key}/{id}")).await?.ok_or_else(gone)?;
        let content_type = content_type(&bytes).ok_or_else(gone)?;
        Ok(Picture {
            bytes,
            content_type,
        })
    }

    async fn read(&self, name: &str) -> ApiResult<Option<Vec<u8>>> {
        let Some(dir) = &self.dir else {
            return Ok(self.memory.get(name).map(|v| v.clone()));
        };
        match tokio::fs::read(dir.join(name)).await {
            Ok(bytes) => Ok(Some(bytes)),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
            Err(e) => Err(failed(e)),
        }
    }

    async fn write(&self, name: String, bytes: Vec<u8>) -> ApiResult<()> {
        let Some(dir) = &self.dir else {
            self.memory.insert(name, bytes);
            return Ok(());
        };
        // Two devices may save at the same time.
        let n = self.counter.fetch_add(1, Ordering::Relaxed);
        let path = dir.join(name);
        tokio::task::spawn_blocking(move || write(&path, n, &bytes))
            .await
            .map_err(failed)?
            .map_err(failed)
    }

    /// Name and age of the pictures of a person.
    async fn pictures(&self, key: &str) -> BTreeMap<String, Duration> {
        let Some(dir) = &self.dir else {
            let prefix = format!("{key}/");
            return self
                .memory
                .iter()
                .filter_map(|e| Some((e.key().strip_prefix(&prefix)?.to_owned(), Duration::ZERO)))
                .collect();
        };
        let dir = dir.join(key);
        tokio::task::spawn_blocking(move || {
            let Ok(entries) = std::fs::read_dir(dir) else {
                return BTreeMap::new();
            };
            entries
                .flatten()
                .filter_map(|e| {
                    let age = e.metadata().ok()?.modified().ok()?.elapsed();
                    Some((e.file_name().into_string().ok()?, age.unwrap_or_default()))
                })
                .collect()
        })
        .await
        .unwrap_or_default()
    }

    async fn forget_unused(&self, key: &str, document: String) {
        let Some(dir) = &self.dir else {
            return;
        };
        for (id, age) in self.pictures(key).await {
            if age > KEEP_UNUSED && !document.contains(&id) {
                let _ = tokio::fs::remove_file(dir.join(key).join(id)).await;
            }
        }
    }
}

fn failed(e: impl Into<anyhow::Error>) -> ApiError {
    ApiError::internal(e.into().context("start page"))
}

fn write(path: &Path, n: u32, payload: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension(format!("{n}.tmp"));
    std::fs::write(&tmp, payload)?;
    std::fs::rename(&tmp, path)
}

/// What the web app reads back must at least have the shape of a page.
fn validate(home: &Value) -> ApiResult<()> {
    let wrong = |why: &str| Err(ApiError::bad_request(why));
    if !home.is_object() {
        return wrong("the start page must be an object");
    }
    if depth(home) > MAX_DEPTH {
        return wrong("the start page is nested too deeply");
    }
    match home.get("widgets") {
        None => {}
        Some(Value::Array(widgets)) => {
            if widgets.len() > MAX_WIDGETS {
                return Err(ApiError::bad_request(format!(
                    "A page has room for {MAX_WIDGETS} widgets."
                )));
            }
            let is_widget = |w: &Value| w["id"].is_string() && w["kind"].is_string();
            if !widgets.iter().all(is_widget) {
                return wrong("every widget needs an id and a kind");
            }
        }
        Some(_) => return wrong("widgets must be a list"),
    }
    Ok(())
}

fn depth(value: &Value) -> usize {
    match value {
        Value::Array(list) => 1 + list.iter().map(depth).max().unwrap_or(0),
        Value::Object(map) => 1 + map.values().map(depth).max().unwrap_or(0),
        _ => 0,
    }
}

/// By content, not by what the browser says. No SVG: it can carry scripts.
fn content_type(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => Some("image/jpeg"),
        [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, ..] => Some("image/png"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("image/webp"),
        _ => None,
    }
}

/// Hex, so that no subject can point outside of the folder.
fn file_key(subject: &str) -> ApiResult<String> {
    use std::fmt::Write as _;
    if subject.is_empty() || subject.len() > MAX_SUBJECT_BYTES {
        return Err(ApiError::bad_request(
            "this account cannot keep a start page",
        ));
    }
    Ok(subject.bytes().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    }))
}
