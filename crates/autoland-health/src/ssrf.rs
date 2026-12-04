use std::net::{IpAddr, SocketAddr};

use autoland_config::{ConfigStore, SsrfConfig};
use ipnet::IpNet;
use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use thiserror::Error;
use url::{Host, Url};

/// Errors produced by SSRF target verification.
#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum SsrfError {
    #[error("invalid probe URL '{url}': {reason}")]
    InvalidUrl { url: String, reason: String },
    #[error("probe target IP {ip} blocked by SSRF policy ({reason})")]
    BlockedIp { ip: IpAddr, reason: String },
    #[error("DNS lookup for '{host}' failed: {reason}")]
    DnsLookup { host: String, reason: String },
}

/// Parsed SSRF enforcement policy constructed from [`SsrfConfig`].
#[derive(Debug, Clone)]
pub struct SsrfPolicy {
    pub block_loopback: bool,
    pub block_link_local: bool,
    pub blocked_nets: Vec<IpNet>,
}

impl SsrfPolicy {
    pub fn from_config(cfg: &SsrfConfig) -> Result<Self, SsrfError> {
        let mut blocked_nets = Vec::with_capacity(cfg.blocked_cidrs.len());
        for cidr in &cfg.blocked_cidrs {
            let net = cidr.parse::<IpNet>().map_err(|e| SsrfError::InvalidUrl {
                url: cidr.clone(),
                reason: format!("invalid blocked CIDR: {e}"),
            })?;
            blocked_nets.push(net);
        }
        Ok(Self {
            block_loopback: cfg.block_loopback,
            block_link_local: cfg.block_link_local,
            blocked_nets,
        })
    }
}

/// Normalizes IPv4-mapped IPv6 addresses (`::ffff:127.0.0.1`) into plain IPv4.
#[must_use]
pub fn normalize_ip(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(IpAddr::V6(v6), IpAddr::V4),
        IpAddr::V4(v4) => IpAddr::V4(v4),
    }
}

/// Validates a single IP address against `policy`.
pub fn validate_ip(raw_ip: IpAddr, policy: &SsrfPolicy) -> Result<(), SsrfError> {
    let ip = normalize_ip(raw_ip);

    if ip.is_unspecified() {
        return Err(SsrfError::BlockedIp {
            ip: raw_ip,
            reason: "unspecified address".to_string(),
        });
    }
    if ip.is_multicast() {
        return Err(SsrfError::BlockedIp {
            ip: raw_ip,
            reason: "multicast address".to_string(),
        });
    }
    if policy.block_loopback && ip.is_loopback() {
        return Err(SsrfError::BlockedIp {
            ip: raw_ip,
            reason: "loopback address".to_string(),
        });
    }
    if policy.block_link_local && is_link_local(ip) {
        return Err(SsrfError::BlockedIp {
            ip: raw_ip,
            reason: "link-local address".to_string(),
        });
    }

    for net in &policy.blocked_nets {
        if net.contains(&raw_ip) || net.contains(&ip) {
            return Err(SsrfError::BlockedIp {
                ip: raw_ip,
                reason: format!("matched blocked CIDR {net}"),
            });
        }
    }

    Ok(())
}

fn is_link_local(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => v4.is_link_local(),
        IpAddr::V6(v6) => (v6.segments()[0] & 0xffc0) == 0xfe80,
    }
}

/// Validates URL scheme and literal IP hosts (which HTTP clients may bypass DNS resolution for).
pub fn validate_url_literal_ip(url: &Url, policy: &SsrfPolicy) -> Result<(), SsrfError> {
    if !matches!(url.scheme(), "http" | "https") {
        return Err(SsrfError::InvalidUrl {
            url: url.to_string(),
            reason: format!("unsupported scheme '{}'", url.scheme()),
        });
    }
    match url.host() {
        Some(Host::Ipv4(v4)) => validate_ip(IpAddr::V4(v4), policy),
        Some(Host::Ipv6(v6)) => validate_ip(IpAddr::V6(v6), policy),
        Some(Host::Domain(domain)) => {
            if let Ok(ip) = domain.parse::<IpAddr>() {
                return validate_ip(ip, policy);
            }
            if policy.block_loopback && domain.eq_ignore_ascii_case("localhost") {
                return Err(SsrfError::BlockedIp {
                    ip: IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
                    reason: "localhost hostname blocked".to_string(),
                });
            }
            Ok(())
        }
        None => Err(SsrfError::InvalidUrl {
            url: url.to_string(),
            reason: "missing host".to_string(),
        }),
    }
}

/// Custom `reqwest` DNS resolver enforcing [`SsrfPolicy`] at connection time (preventing DNS rebinding).
#[derive(Clone)]
pub struct SsrfSafeResolver {
    config_store: ConfigStore,
}

impl SsrfSafeResolver {
    #[must_use]
    pub fn new(config_store: ConfigStore) -> Self {
        Self { config_store }
    }
}

impl Resolve for SsrfSafeResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        let cfg = self.config_store.current();
        let ssrf_cfg = cfg.health.ssrf.clone();

        Box::pin(async move {
            let policy = SsrfPolicy::from_config(&ssrf_cfg)
                .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync>)?;

            if policy.block_loopback && host.eq_ignore_ascii_case("localhost") {
                return Err(Box::new(SsrfError::BlockedIp {
                    ip: IpAddr::V4(std::net::Ipv4Addr::LOCALHOST),
                    reason: "localhost hostname blocked".to_string(),
                })
                    as Box<dyn std::error::Error + Send + Sync>);
            }

            let resolved = tokio::net::lookup_host((host.as_str(), 0))
                .await
                .map_err(|e| {
                    Box::new(SsrfError::DnsLookup {
                        host: host.clone(),
                        reason: e.to_string(),
                    }) as Box<dyn std::error::Error + Send + Sync>
                })?;

            let mut allowed: Vec<SocketAddr> = Vec::new();
            let mut last_err: Option<SsrfError> = None;

            for addr in resolved {
                match validate_ip(addr.ip(), &policy) {
                    Ok(()) => allowed.push(addr),
                    Err(err) => last_err = Some(err),
                }
            }

            if allowed.is_empty() {
                let err = last_err.unwrap_or_else(|| SsrfError::DnsLookup {
                    host,
                    reason: "no valid addresses resolved".to_string(),
                });
                return Err(Box::new(err) as Box<dyn std::error::Error + Send + Sync>);
            }

            let iter: Addrs = Box::new(allowed.into_iter());
            Ok(iter)
        })
    }
}
