use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use autoland_core::{Config, GuideConfig, PERM_RBAC_MANAGE};
use kronos_auth::Principal;
use kronos_http::ApiError;
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GuideEntryDto {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub app_slug: Option<String>,
    pub destination_name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub badge: Option<String>,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub sort_order: i32,
}

impl From<&GuideConfig> for GuideEntryDto {
    fn from(g: &GuideConfig) -> Self {
        Self {
            id: g.id.clone(),
            title: g.title.clone(),
            description: g.description.clone(),
            app_slug: g.app_slug.clone(),
            destination_name: g.destination_name.clone(),
            url: g.url.clone(),
            badge: g.badge.clone(),
            groups: g.groups.clone(),
            sort_order: g.sort_order,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpsertGuideRequest {
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub app_slug: Option<String>,
    pub destination_name: String,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub badge: Option<String>,
    #[serde(default)]
    pub groups: Vec<String>,
    #[serde(default)]
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GuidesResponse {
    pub guides: Vec<GuideEntryDto>,
    pub persistent: bool,
    pub available_groups: Vec<String>,
}

#[derive(Clone)]
pub struct GuideStore {
    path: Option<PathBuf>,
    entries: Arc<RwLock<Vec<GuideEntryDto>>>,
    seq: Arc<AtomicU64>,
}

impl GuideStore {
    pub fn open(cfg: &Config) -> Self {
        let path = cfg.guides_store_path.clone().or_else(|| {
            cfg.rbac_store_path
                .as_ref()
                .map(|p| p.with_file_name("where-guides.json"))
        });

        let initial = match path.as_deref().and_then(read_from_disk) {
            Some(loaded) => loaded,
            None => cfg.guides.iter().map(GuideEntryDto::from).collect(),
        };

        Self {
            path,
            entries: Arc::new(RwLock::new(initial)),
            seq: Arc::new(AtomicU64::new(1)),
        }
    }

    #[must_use]
    pub fn is_persistent(&self) -> bool {
        self.path.is_some()
    }

    #[must_use]
    pub fn can_manage(principal: &Principal) -> bool {
        principal.is_admin() || principal.has_permission(PERM_RBAC_MANAGE)
    }

    pub async fn visible_for(
        &self,
        principal: &Principal,
        include_all_for_admin: bool,
    ) -> Vec<GuideEntryDto> {
        let guard = self.entries.read().await;
        let show_all = include_all_for_admin && Self::can_manage(principal);
        let mut out: Vec<GuideEntryDto> = guard
            .iter()
            .filter(|g| {
                if show_all || g.groups.is_empty() {
                    return true;
                }
                g.groups.iter().any(|target| {
                    principal
                        .groups
                        .iter()
                        .any(|ug| ug.eq_ignore_ascii_case(target.trim()))
                })
            })
            .cloned()
            .collect();
        out.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.title.cmp(&b.title))
        });
        out
    }

    pub async fn list_all(&self) -> Vec<GuideEntryDto> {
        let mut out = self.entries.read().await.clone();
        out.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.title.cmp(&b.title))
        });
        out
    }

    pub async fn create(&self, req: UpsertGuideRequest) -> Result<GuideEntryDto, ApiError> {
        let entry = self.normalize(None, req)?;
        let mut guard = self.entries.write().await;
        guard.push(entry.clone());
        self.persist(&guard).await?;
        Ok(entry)
    }

    pub async fn update(
        &self,
        id: &str,
        req: UpsertGuideRequest,
    ) -> Result<GuideEntryDto, ApiError> {
        let updated = self.normalize(Some(id.to_string()), req)?;
        let mut guard = self.entries.write().await;
        let Some(pos) = guard.iter().position(|g| g.id == id) else {
            return Err(ApiError::not_found(format!("guide '{id}' not found")));
        };
        guard[pos] = updated.clone();
        self.persist(&guard).await?;
        Ok(updated)
    }

    pub async fn delete(&self, id: &str) -> Result<(), ApiError> {
        let mut guard = self.entries.write().await;
        let before = guard.len();
        guard.retain(|g| g.id != id);
        if guard.len() == before {
            return Err(ApiError::not_found(format!("guide '{id}' not found")));
        }
        self.persist(&guard).await?;
        Ok(())
    }

    fn normalize(
        &self,
        id: Option<String>,
        req: UpsertGuideRequest,
    ) -> Result<GuideEntryDto, ApiError> {
        let title = req.title.trim().to_string();
        if title.is_empty() {
            return Err(ApiError::bad_request("title is required"));
        }
        let destination_name = req.destination_name.trim().to_string();
        if destination_name.is_empty() {
            return Err(ApiError::bad_request("destinationName is required"));
        }
        let app_slug = req
            .app_slug
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let url = req
            .url
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        if let Some(u) = url.as_deref() {
            let parsed = reqwest::Url::parse(u)
                .map_err(|e| ApiError::bad_request(format!("invalid url '{u}': {e}")))?;
            if !matches!(parsed.scheme(), "http" | "https") {
                return Err(ApiError::bad_request(
                    "url must start with http:// or https://",
                ));
            }
        }
        if app_slug.is_none() && url.is_none() {
            return Err(ApiError::bad_request(
                "choose an app or provide a destination URL",
            ));
        }

        let mut seen = BTreeSet::new();
        let mut groups = Vec::new();
        for raw in req.groups {
            let g = raw.trim();
            if !g.is_empty() && seen.insert(g.to_ascii_lowercase()) {
                groups.push(g.to_string());
            }
        }

        let id = id.unwrap_or_else(|| {
            let n = self.seq.fetch_add(1, Ordering::Relaxed);
            let ts = chrono::Utc::now().timestamp_millis();
            format!("guide-{ts}-{n}")
        });

        Ok(GuideEntryDto {
            id,
            title,
            description: req
                .description
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
            app_slug,
            destination_name,
            url,
            badge: req
                .badge
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToString::to_string),
            groups,
            sort_order: req.sort_order,
        })
    }

    async fn persist(&self, entries: &[GuideEntryDto]) -> Result<(), ApiError> {
        let Some(path) = self.path.clone() else {
            return Ok(());
        };
        let payload = serde_json::to_vec_pretty(entries)
            .map_err(|e| ApiError::internal(anyhow::anyhow!("failed to serialize guides: {e}")))?;
        tokio::task::spawn_blocking(move || write_to_disk(&path, &payload))
            .await
            .map_err(|e| ApiError::internal(anyhow::anyhow!("guide save task failed: {e}")))?
            .map_err(|e| ApiError::internal(anyhow::anyhow!("failed to save guides: {e}")))
    }
}

fn read_from_disk(path: &Path) -> Option<Vec<GuideEntryDto>> {
    let bytes = std::fs::read(path).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_to_disk(path: &Path, payload: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, payload)?;
    if std::fs::rename(&tmp, path).is_err() {
        std::fs::write(path, payload)?;
        let _ = std::fs::remove_file(&tmp);
    }
    Ok(())
}
