pub mod client;
pub mod icon_proxy;
pub mod overlay;
pub mod types;

pub use client::{AuthentikClient, AuthentikError, build_dev_applications, resolve_api_base};
pub use icon_proxy::{IconAsset, IconProxy, resolve_icon_url};
pub use overlay::merge_portal_catalog;
pub use types::{
    AppSource, AuthentikApplication, AuthentikUser, CheckAccessResponse, MergedCatalog,
    PaginatedResponse, PortalApp, PortalGroup,
};
