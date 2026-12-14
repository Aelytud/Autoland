use std::collections::{BTreeMap, HashMap, HashSet};

use autoland_core::Config;
use kronos_auth::Principal;
use tracing::warn;
use url::Url;

use crate::client::percent_encode_path_segment;
use crate::types::{AppSource, AuthentikApplication, MergedCatalog, PortalApp, PortalGroup};

const DEFAULT_GROUP: &str = "Applications";
const DEFAULT_SORT_ORDER: i32 = 1000;

/// Merges live Authentik applications with declarative YAML `overrides` and RBAC-scoped `bookmarks`.
#[must_use]
pub fn merge_portal_catalog(
    authentik_apps: Vec<AuthentikApplication>,
    principal: &Principal,
    cfg: &Config,
) -> MergedCatalog {
    let hidden: HashSet<&str> = cfg
        .overrides
        .hidden_slugs
        .iter()
        .map(String::as_str)
        .collect();
    let user_groups: HashSet<&str> = principal.groups.iter().map(String::as_str).collect();

    let mut apps = Vec::new();
    let mut icon_sources = BTreeMap::new();
    let mut seen_slugs = HashSet::new();

    for ak in authentik_apps {
        if hidden.contains(ak.slug.as_str()) {
            continue;
        }
        let Some(launch_url) = ak
            .launch_url
            .as_deref()
            .and_then(|raw| resolve_launch_url(raw, cfg))
        else {
            continue;
        };

        let ov = cfg.overrides.apps.get(&ak.slug);
        let name = ov
            .and_then(|o| o.name.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(ak.name);

        let group = ov
            .and_then(|o| o.group.clone())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                let g = ak.group.trim();
                if g.is_empty() {
                    None
                } else {
                    Some(g.to_string())
                }
            })
            .unwrap_or_else(|| DEFAULT_GROUP.to_string());

        let description = ov
            .and_then(|o| o.description.clone())
            .or_else(|| non_empty_string(&ak.meta_description));

        let publisher = non_empty_string(&ak.meta_publisher);

        let raw_icon = ov
            .and_then(|o| o.icon.clone())
            .or(ak.meta_icon)
            .filter(|s| !s.trim().is_empty());

        let (icon_url, icon_name) = resolve_icon_fields(&ak.slug, raw_icon, &mut icon_sources);

        let open_in_new_tab = ov
            .and_then(|o| o.open_in_new_tab)
            .or(ak.open_in_new_tab)
            .unwrap_or(cfg.portal.open_links_in_new_tab_default);

        let sort_order = ov.and_then(|o| o.sort_order).unwrap_or(DEFAULT_SORT_ORDER);
        let tags = ov.map_or_default(|o| o.tags.clone());
        let badge = ov.and_then(|o| o.badge.clone());
        let probe_disabled = ov.and_then(|o| o.probe_disabled).unwrap_or(false);
        let probe_url = ov
            .and_then(|o| o.probe_url.clone())
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                if ak.has_user_placeholder {
                    None
                } else {
                    Some(launch_url.clone())
                }
            });
        let probe_expected_status = ov.and_then(|o| o.probe_expected_status.clone());

        seen_slugs.insert(ak.slug.clone());
        apps.push(PortalApp {
            id: ak.slug.clone(),
            slug: ak.slug,
            source: AppSource::Authentik,
            name,
            group,
            launch_url,
            open_in_new_tab,
            icon_url,
            icon_name,
            description,
            publisher,
            tags,
            badge,
            sort_order,
            probe_disabled,
            probe_url,
            probe_expected_status,
            has_user_placeholder: ak.has_user_placeholder,
        });
    }

    // Merge RBAC-scoped static YAML bookmarks
    for bm in &cfg.bookmarks {
        if !bm.allowed_groups.is_empty()
            && !principal.is_admin()
            && !bm
                .allowed_groups
                .iter()
                .any(|g| user_groups.contains(g.as_str()))
        {
            continue;
        }
        if seen_slugs.contains(&bm.id) {
            warn!(
                id = %bm.id,
                "bookmark id collides with Authentik application slug; skipping bookmark"
            );
            continue;
        }

        let group = if bm.group.trim().is_empty() {
            DEFAULT_GROUP.to_string()
        } else {
            bm.group.clone()
        };
        let raw_icon = bm.icon.clone().filter(|s| !s.trim().is_empty());
        let (icon_url, icon_name) = resolve_icon_fields(&bm.id, raw_icon, &mut icon_sources);
        let probe_url = bm
            .probe_url
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| Some(bm.url.clone()));

        apps.push(PortalApp {
            id: bm.id.clone(),
            slug: bm.id.clone(),
            source: AppSource::Bookmark,
            name: bm.name.clone(),
            group,
            launch_url: bm.url.clone(),
            open_in_new_tab: bm
                .open_in_new_tab
                .unwrap_or(cfg.portal.open_links_in_new_tab_default),
            icon_url,
            icon_name,
            description: bm.description.clone().filter(|s| !s.trim().is_empty()),
            publisher: None,
            tags: bm.tags.clone(),
            badge: bm.badge.clone(),
            sort_order: bm.sort_order.unwrap_or(DEFAULT_SORT_ORDER),
            probe_disabled: bm.probe_disabled,
            probe_url,
            probe_expected_status: bm.probe_expected_status.clone(),
            has_user_placeholder: false,
        });
    }

    let group_rank: HashMap<&str, usize> = cfg
        .overrides
        .group_order
        .iter()
        .enumerate()
        .map(|(idx, g)| (g.as_str(), idx))
        .collect();

    apps.sort_by(|a, b| {
        let ra = group_rank
            .get(a.group.as_str())
            .copied()
            .unwrap_or(usize::MAX);
        let rb = group_rank
            .get(b.group.as_str())
            .copied()
            .unwrap_or(usize::MAX);
        ra.cmp(&rb)
            .then_with(|| {
                a.group
                    .to_ascii_lowercase()
                    .cmp(&b.group.to_ascii_lowercase())
            })
            .then_with(|| a.sort_order.cmp(&b.sort_order))
            .then_with(|| {
                a.name
                    .to_ascii_lowercase()
                    .cmp(&b.name.to_ascii_lowercase())
            })
    });

    let mut seen_groups = HashSet::new();
    let mut groups = Vec::new();
    for app in &apps {
        if seen_groups.insert(app.group.clone()) {
            let gov = cfg.overrides.groups.get(&app.group);
            groups.push(PortalGroup {
                name: app.group.clone(),
                title: gov
                    .and_then(|g| g.title.clone())
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| app.group.clone()),
                icon: gov.and_then(|g| g.icon.clone()),
            });
        }
    }

    MergedCatalog {
        apps,
        groups,
        icon_sources,
    }
}

fn resolve_launch_url(raw: &str, cfg: &Config) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with("//") {
        return None;
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Some(trimmed.to_string());
    }
    if !trimmed.starts_with('/') {
        return None;
    }
    let base_raw = if !cfg.authentik.public_url.trim().is_empty() {
        cfg.authentik.public_url.trim()
    } else if !cfg.authentik.internal_url.trim().is_empty() {
        cfg.authentik.internal_url.trim()
    } else {
        return None;
    };
    let base = Url::parse(base_raw).ok()?;
    base.join(trimmed).ok().map(|u| u.to_string())
}

fn non_empty_string(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn resolve_icon_fields(
    slug: &str,
    raw_icon: Option<String>,
    icon_sources: &mut BTreeMap<String, String>,
) -> (Option<String>, Option<String>) {
    let Some(icon) = raw_icon else {
        return (None, None);
    };
    let trimmed = icon.trim();
    if trimmed.starts_with("i-") {
        return (None, Some(trimmed.to_string()));
    }
    if trimmed.starts_with("fa://") {
        return (None, None);
    }
    if !trimmed.is_empty()
        && !trimmed.contains('/')
        && !trimmed.contains(':')
        && trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
    {
        return (None, Some(trimmed.to_string()));
    }
    if !(trimmed.starts_with("http://")
        || trimmed.starts_with("https://")
        || (trimmed.starts_with('/') && !trimmed.starts_with("//")))
    {
        return (None, None);
    }
    icon_sources.insert(slug.to_string(), trimmed.to_string());
    let encoded_slug = percent_encode_path_segment(slug);
    (Some(format!("/api/v1/icons/{encoded_slug}")), None)
}
