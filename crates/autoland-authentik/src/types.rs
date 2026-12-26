use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Paginated Authentik v3 REST list response.
#[derive(Debug, Clone, Deserialize)]
pub struct PaginatedResponse<T> {
    #[serde(default)]
    pub pagination: Option<PaginationMeta>,
    #[serde(default = "Vec::new")]
    pub results: Vec<T>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PaginationMeta {
    #[serde(default)]
    pub next: Option<u64>,
    #[serde(default)]
    pub current: Option<u64>,
    #[serde(default)]
    pub total_pages: Option<u64>,
}

/// The part of userinfo that the `applications` scope adds.
#[derive(Debug, Deserialize)]
pub struct ApplicationClaims {
    #[serde(default)]
    pub applications: Option<Vec<AuthentikApplication>>,
}

/// Application model returned by `/api/v3/core/applications/`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthentikApplication {
    pub pk: String,
    pub name: String,
    pub slug: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub launch_url: Option<String>,
    #[serde(default)]
    pub open_in_new_tab: Option<bool>,
    #[serde(default)]
    pub meta_icon: Option<String>,
    #[serde(default)]
    pub meta_description: String,
    #[serde(default)]
    pub meta_publisher: String,
    #[serde(skip)]
    pub has_user_placeholder: bool,
}

/// Minimal user representation from `/api/v3/core/users/`.
#[derive(Debug, Clone, Deserialize)]
pub struct AuthentikUser {
    pub pk: u64,
    pub username: String,
}

/// Response from `/api/v3/core/applications/{slug}/check_access/`.
#[derive(Debug, Clone, Deserialize)]
pub struct CheckAccessResponse {
    #[serde(default)]
    pub passing: bool,
    #[serde(default)]
    pub messages: Vec<String>,
}

/// Origin of a portal entry after merging Authentik and declarative YAML configuration.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum AppSource {
    Authentik,
    Bookmark,
}

/// Normalized application or bookmark returned to `autoland-web`.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortalApp {
    pub id: String,
    pub slug: String,
    pub source: AppSource,
    pub name: String,
    pub group: String,
    pub launch_url: String,
    pub open_in_new_tab: bool,
    pub icon_url: Option<String>,
    pub icon_name: Option<String>,
    pub description: Option<String>,
    pub publisher: Option<String>,
    pub tags: Vec<String>,
    pub badge: Option<String>,
    pub sort_order: i32,
    pub probe_disabled: bool,
    #[serde(skip)]
    pub probe_url: Option<String>,
    #[serde(skip)]
    pub probe_expected_status: Option<Vec<u16>>,
    #[serde(skip)]
    pub has_user_placeholder: bool,
}

/// Group metadata used by the frontend to order and decorate sections.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PortalGroup {
    pub name: String,
    pub title: String,
    pub icon: Option<String>,
}

/// Complete merged portal catalog together with server-only icon source map.
#[derive(Debug, Clone)]
pub struct MergedCatalog {
    pub apps: Vec<PortalApp>,
    pub groups: Vec<PortalGroup>,
    pub icon_sources: BTreeMap<String, String>,
}
