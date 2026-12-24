use std::sync::Arc;

use kronos_rbac::{
    AccessLevel, PermissionCatalog, PermissionDef, RbacConfig, RbacService, RbacStore,
};

use crate::config::Config;

pub const PERM_APPS_READ: &str = "apps.read";
pub const PERM_APPS_REFRESH: &str = "apps.refresh";
pub const PERM_RBAC_READ: &str = "rbac.read";
pub const PERM_RBAC_MANAGE: &str = "rbac.manage";

pub const PERMISSIONS: &[PermissionDef] = &[
    PermissionDef {
        key: PERM_APPS_READ,
        domain: "Portal",
        label: "View applications & status",
        description: "Browse the application catalog, launch URLs, icons, and health status.",
        access: AccessLevel::Read,
    },
    PermissionDef {
        key: PERM_APPS_REFRESH,
        domain: "Portal",
        label: "Refresh application catalog",
        description: "Trigger an on-demand catalog refresh from Authentik.",
        access: AccessLevel::Write,
    },
    PermissionDef {
        key: PERM_RBAC_READ,
        domain: "Access",
        label: "View groups & permissions",
        description: "Inspect Authentik group mappings and their permission matrix.",
        access: AccessLevel::Read,
    },
    PermissionDef {
        key: PERM_RBAC_MANAGE,
        domain: "Access",
        label: "Manage groups & permissions",
        description: "Create, edit, and delete Authentik group permission assignments.",
        access: AccessLevel::Manage,
    },
];

pub const DEFAULT_ACCESS_PERMISSIONS: &[&str] = &[PERM_APPS_READ, PERM_APPS_REFRESH];

pub fn catalog() -> PermissionCatalog {
    PermissionCatalog::new(PERMISSIONS)
}

pub fn default_rbac_config() -> RbacConfig {
    RbacConfig::for_app("autoland")
}

pub fn build_rbac_service(store: Arc<dyn RbacStore>, cfg: &Config) -> RbacService {
    let mut bootstrap_admins = Vec::new();
    if let Some(groups) = cfg.auth.roles.get("admin") {
        bootstrap_admins.extend(groups.iter().cloned());
    }
    RbacService::new(
        store,
        catalog(),
        cfg.rbac.clone(),
        DEFAULT_ACCESS_PERMISSIONS.iter().copied(),
        bootstrap_admins,
    )
    .with_directory(kronos_rbac::Directory::new(
        &cfg.rbac.directory,
        &cfg.auth.oidc,
    ))
}
