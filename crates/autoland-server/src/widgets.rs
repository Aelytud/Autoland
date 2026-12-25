//! Data for widgets that a browser cannot fetch itself: weather, news feeds and the cluster.

use std::sync::Arc;
use std::time::{Duration, Instant};

use autoland_core::{Config, ConfigStore};
use autoland_health::ssrf::{SsrfPolicy, SsrfSafeResolver, validate_url_literal_ip};
use dashmap::DashMap;
use futures::StreamExt as _;
use kronos_http::{ApiError, ApiResult};
use reqwest::redirect::Policy;
use reqwest::{Client, Url};
use serde::Serialize;
use serde_json::{Value, json};

const TIMEOUT: Duration = Duration::from_secs(8);
const WEATHER_TTL: Duration = Duration::from_mins(15);
const FEED_TTL: Duration = Duration::from_mins(10);
const CLUSTER_TTL: Duration = Duration::from_secs(15);
/// How long after its time an answer still stands in for one that failed.
const MAX_STALE: Duration = Duration::from_hours(6);
const MAX_FEED_BYTES: usize = 3_000_000;
const MAX_FEED_ITEMS: usize = 30;
const MAX_TEXT_CHARS: usize = 240;
const MAX_CACHED: usize = 500;

/// Feeds are addresses that people type in: only public ones, never the network behind the server.
const PRIVATE_NETS: &[&str] = &[
    "0.0.0.0/8",
    "10.0.0.0/8",
    "100.64.0.0/10",
    "172.16.0.0/12",
    "192.0.0.0/24",
    "192.168.0.0/16",
    "198.18.0.0/15",
    "224.0.0.0/3",
    "64:ff9b::/96",
    "2002::/16",
    "fc00::/7",
    "fec0::/10",
    "ff00::/8",
];

#[derive(Debug, Clone, Serialize)]
pub struct Feed {
    pub title: String,
    pub items: Vec<FeedItem>,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeedItem {
    pub title: String,
    pub url: String,
    pub date: Option<chrono::DateTime<chrono::Utc>>,
    /// The first lines, without markup.
    pub text: Option<String>,
    /// Loaded by the browser, so only addresses it may load.
    pub image: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cluster {
    pub nodes: Vec<ClusterNode>,
    pub storage_used_bytes: Option<f64>,
    pub storage_total_bytes: Option<f64>,
    pub alerts: Vec<ClusterAlert>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClusterNode {
    pub name: String,
    pub ready: bool,
    pub cpu_pct: Option<f64>,
    pub memory_pct: Option<f64>,
    pub temperature: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClusterAlert {
    pub name: String,
    pub severity: String,
    pub count: usize,
}

struct Cached {
    until: Instant,
    value: Value,
}

#[derive(Clone)]
pub struct WidgetClient {
    http: Client,
    /// Follows nothing into private networks.
    public: Client,
    /// The same rule for addresses that are numbers, which no resolver sees.
    policy: SsrfPolicy,
    cache: Arc<DashMap<String, Cached>>,
}

impl WidgetClient {
    pub fn new() -> anyhow::Result<Self> {
        let http = Client::builder()
            .timeout(TIMEOUT)
            .redirect(Policy::none())
            .build()?;
        let mut guard = Config::default();
        guard
            .health
            .ssrf
            .blocked_cidrs
            .extend(PRIVATE_NETS.iter().map(ToString::to_string));
        let policy = SsrfPolicy::from_config(&guard.health.ssrf)?;
        let on_redirect = policy.clone();
        let public = Client::builder()
            .timeout(TIMEOUT)
            .user_agent("Autoland")
            .dns_resolver(Arc::new(SsrfSafeResolver::new(ConfigStore::fixed(guard))))
            .redirect(Policy::custom(move |attempt| {
                if attempt.previous().len() >= 4 {
                    attempt.stop()
                } else if validate_url_literal_ip(attempt.url(), &on_redirect).is_err() {
                    attempt.error("redirect into a private network")
                } else {
                    attempt.follow()
                }
            }))
            .build()?;
        Ok(Self {
            http,
            public,
            policy,
            cache: Arc::default(),
        })
    }

    async fn cached<T: Serialize>(
        &self,
        key: String,
        ttl: Duration,
        fetch: impl Future<Output = ApiResult<T>>,
    ) -> ApiResult<Value> {
        if let Some(hit) = self.cache.get(&key).filter(|c| c.until > Instant::now()) {
            return Ok(hit.value.clone());
        }
        let value = match fetch.await {
            Ok(fresh) => serde_json::to_value(fresh)
                .map_err(|e| ApiError::internal(anyhow::Error::new(e)))?,
            // An answer from before is better than none.
            Err(e) => {
                return self
                    .cache
                    .get(&key)
                    .filter(|c| c.until + MAX_STALE > Instant::now())
                    .map(|c| c.value.clone())
                    .ok_or(e);
            }
        };
        if self.cache.len() >= MAX_CACHED {
            self.cache.retain(|_, c| c.until > Instant::now());
        }
        if self.cache.len() < MAX_CACHED {
            let until = Instant::now() + ttl;
            let cached = Cached {
                until,
                value: value.clone(),
            };
            self.cache.insert(key, cached);
        }
        Ok(value)
    }

    /// Towns for a name.
    pub async fn places(&self, cfg: &Config, query: &str) -> ApiResult<Value> {
        let query = query.trim();
        if query.chars().count() < 2 {
            return Ok(json!([]));
        }
        let url = with_query(
            &cfg.widgets.weather.places_url,
            &[("name", query), ("count", "8"), ("format", "json")],
        )?;
        let key = format!("places:{}", query.to_lowercase());
        self.cached(key, WEATHER_TTL, async {
            let mut body: Value = self.get_json(url, "The weather service").await?;
            let places: Vec<Value> = body["results"]
                .as_array_mut()
                .map_or_default(std::mem::take)
                .into_iter()
                .map(|p| {
                    json!({
                        "name": p["name"], "region": p["admin1"], "country": p["country"],
                        "lat": p["latitude"], "lon": p["longitude"],
                    })
                })
                .collect();
            Ok(places)
        })
        .await
    }

    /// Now, the next hours and the next days at a place.
    pub async fn weather(&self, cfg: &Config, lat: f64, lon: f64) -> ApiResult<Value> {
        if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
            return Err(ApiError::bad_request("no such place"));
        }
        // About a kilometre: precise enough, and neighbours share an answer.
        let (lat, lon) = (format!("{lat:.2}"), format!("{lon:.2}"));
        let url = with_query(
            &cfg.widgets.weather.forecast_url,
            &[
                ("latitude", &lat),
                ("longitude", &lon),
                ("timezone", "auto"),
                ("forecast_days", "7"),
                ("forecast_hours", "24"),
                (
                    "current",
                    "temperature_2m,apparent_temperature,weather_code,wind_speed_10m,relative_humidity_2m,is_day",
                ),
                (
                    "hourly",
                    "temperature_2m,precipitation_probability,weather_code",
                ),
                (
                    "daily",
                    "weather_code,temperature_2m_max,temperature_2m_min,precipitation_probability_max,sunrise,sunset",
                ),
            ],
        )?;
        self.cached(format!("weather:{lat}:{lon}"), WEATHER_TTL, async {
            let body: Value = self.get_json(url, "The weather service").await?;
            Ok(json!({
                "current": body["current"], "hourly": body["hourly"], "daily": body["daily"],
            }))
        })
        .await
    }

    /// Headlines of an RSS, Atom or JSON feed.
    pub async fn feed(&self, raw: &str) -> ApiResult<Value> {
        let url = Url::parse(raw.trim())
            .ok()
            .filter(|u| matches!(u.scheme(), "http" | "https"))
            .ok_or_else(|| ApiError::bad_request("Enter the full address of a feed."))?;
        validate_url_literal_ip(&url, &self.policy)
            .map_err(|_| ApiError::bad_request("Only feeds on the internet can be read."))?;
        self.cached(format!("feed:{url}"), FEED_TTL, async {
            let gone = || ApiError::bad_gateway("The feed cannot be reached.");
            let response = self
                .public
                .get(url.clone())
                .send()
                .await
                .and_then(reqwest::Response::error_for_status)
                .map_err(|e| gone().source(e))?;
            let mut stream = response.bytes_stream();
            let mut bytes = Vec::new();
            while let Some(chunk) = stream.next().await {
                bytes.extend_from_slice(&chunk.map_err(|e| gone().source(e))?);
                if bytes.len() > MAX_FEED_BYTES {
                    return Err(ApiError::bad_gateway("The feed is too large."));
                }
            }
            let feed = feed_rs::parser::parse(bytes.as_slice())
                .map_err(|_| ApiError::bad_request("There is no feed at this address."))?;
            Ok(Feed {
                title: feed
                    .title
                    .and_then(|t| plain(&t.content, 80))
                    .unwrap_or_else(|| host(&url)),
                items: feed
                    .entries
                    .into_iter()
                    .filter_map(|e| {
                        let link = e
                            .links
                            .into_iter()
                            .map(|l| l.href)
                            .find(|h| h.starts_with("https://") || h.starts_with("http://"))?;
                        let image = e
                            .media
                            .iter()
                            .flat_map(|m| {
                                let small = m.thumbnails.iter().map(|t| t.image.uri.clone());
                                let pictures = m.content.iter().filter(|c| {
                                    c.content_type.as_ref().is_some_and(|t| t.ty() == "image")
                                });
                                small.chain(
                                    pictures
                                        .filter_map(|c| c.url.as_ref())
                                        .map(ToString::to_string),
                                )
                            })
                            .find(|u| u.starts_with("https://"));
                        let html = e
                            .summary
                            .map(|t| t.content)
                            .or_else(|| e.content.and_then(|c| c.body))
                            .unwrap_or_default();
                        Some(FeedItem {
                            title: plain(&e.title?.content, MAX_TEXT_CHARS)?,
                            text: plain(&html, MAX_TEXT_CHARS),
                            image,
                            url: link,
                            date: e.published.or(e.updated),
                        })
                    })
                    .take(MAX_FEED_ITEMS)
                    .collect(),
            })
        })
        .await
    }

    /// Load of the nodes, space and what is wrong, from Prometheus or `VictoriaMetrics`.
    pub async fn cluster(&self, cfg: &Config) -> ApiResult<Value> {
        let Some(base) = cfg.widgets.cluster.metrics_url.as_deref() else {
            return Err(ApiError::not_found("widgets.cluster is not set up"));
        };
        let named =
            |q: &str| format!("({q}) * on (instance) group_left (nodename) node_uname_info");
        self.cached("cluster".to_owned(), CLUSTER_TTL, async {
            let cpu = named("100 * (1 - avg by (instance) (rate(node_cpu_seconds_total{mode=\"idle\"}[5m])))");
            let memory = named("100 * (1 - node_memory_MemAvailable_bytes / node_memory_MemTotal_bytes)");
            let temperature = named("max by (instance) (node_hwmon_temp_celsius)");
            // Without the nodes there is nothing to show; the rest may be missing.
            let ready = self.query(base, "kube_node_status_condition{condition=\"Ready\",status=\"true\"}", "node").await?;
            let (cpu, memory, temperature, used, total, alerts) = tokio::join!(
                self.query(base, &cpu, "nodename"),
                self.query(base, &memory, "nodename"),
                self.query(base, &temperature, "nodename"),
                self.query(base, "sum(longhorn_node_storage_usage_bytes)", ""),
                self.query(base, "sum(longhorn_node_storage_capacity_bytes)", ""),
                self.query(base, "count by (alertname, severity) (ALERTS{alertstate=\"firing\",severity=~\"warning|critical\"})", "alertname"),
            );
            let [cpu, memory, temperature, used, total, alerts] =
                [cpu, memory, temperature, used, total, alerts].map(|r| {
                    r.unwrap_or_else(|e| {
                        tracing::debug!(error = %e, "a query for the cluster widget failed");
                        Vec::new()
                    })
                });
            let of = |list: &[Sample], node: &str| list.iter().find(|s| s.name == node).map(|s| s.value);
            let mut nodes: Vec<ClusterNode> = ready
                .into_iter()
                .map(|n| ClusterNode {
                    ready: n.value > 0.0,
                    cpu_pct: of(&cpu, &n.name),
                    memory_pct: of(&memory, &n.name),
                    temperature: of(&temperature, &n.name),
                    name: n.name,
                })
                .collect();
            nodes.sort_by(|a, b| a.name.cmp(&b.name));
            let mut alerts: Vec<ClusterAlert> = alerts
                .into_iter()
                .map(|a| ClusterAlert {
                    name: a.name,
                    severity: a.severity,
                    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                    count: a.value.max(0.0) as usize,
                })
                .collect();
            alerts.sort_by(|a, b| (&a.severity, &a.name).cmp(&(&b.severity, &b.name)));
            Ok(Cluster {
                nodes,
                storage_used_bytes: used.first().map(|s| s.value),
                storage_total_bytes: total.first().map(|s| s.value),
                alerts,
            })
        })
        .await
    }

    async fn query(&self, base: &str, query: &str, label: &str) -> ApiResult<Vec<Sample>> {
        let url = with_query(
            &format!("{}/api/v1/query", base.trim_end_matches('/')),
            &[("query", query)],
        )?;
        let body: Value = self.get_json(url, "The metrics server").await?;
        let samples = body["data"]["result"].as_array().map(Vec::as_slice);
        Ok(samples
            .unwrap_or_default()
            .iter()
            .filter_map(|r| {
                Some(Sample {
                    name: r["metric"][label].as_str().unwrap_or_default().to_owned(),
                    severity: r["metric"]["severity"]
                        .as_str()
                        .unwrap_or_default()
                        .to_owned(),
                    value: r["value"][1]
                        .as_str()?
                        .parse()
                        .ok()
                        .filter(|v: &f64| v.is_finite())?,
                })
            })
            .collect())
    }

    async fn get_json(&self, url: Url, who: &str) -> ApiResult<Value> {
        let failed = |e: reqwest::Error| {
            ApiError::bad_gateway(format!("{who} does not answer.")).source(e.without_url())
        };
        self.http
            .get(url)
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(failed)?
            .json()
            .await
            .map_err(failed)
    }
}

struct Sample {
    name: String,
    severity: String,
    value: f64,
}

fn with_query(base: &str, query: &[(&str, &str)]) -> ApiResult<Url> {
    Url::parse_with_params(base, query)
        .map_err(|e| ApiError::internal(anyhow::Error::new(e).context("address of a widget")))
}

fn host(url: &Url) -> String {
    url.host_str().unwrap_or_default().to_owned()
}

/// Text without tags and entities, cut at a word.
fn plain(html: &str, max: usize) -> Option<String> {
    let mut text = String::new();
    let mut rest = html;
    // A tag ends a word, and scripts are no text.
    while let Some(start) = rest.find('<') {
        text.push_str(&rest[..start]);
        text.push(' ');
        rest = &rest[start..];
        let name = rest[1..].to_ascii_lowercase();
        let end = ["script", "style"]
            .iter()
            .find(|t| name.starts_with(**t))
            .and_then(|t| Some(name.find(&format!("</{t}"))? + 1))
            .unwrap_or(0);
        match rest[end..].find('>') {
            Some(close) => rest = &rest[end + close + 1..],
            None => rest = "",
        }
    }
    text.push_str(rest);
    for (entity, sign) in [
        ("&nbsp;", " "),
        ("&#160;", " "),
        ("&lt;", "<"),
        ("&gt;", ">"),
        ("&quot;", "\""),
        ("&#34;", "\""),
        ("&#39;", "'"),
        ("&#039;", "'"),
        ("&apos;", "'"),
        ("&#8217;", "\u{2019}"),
        ("&#8230;", "\u{2026}"),
        ("&hellip;", "\u{2026}"),
        ("&amp;", "&"),
    ] {
        text = text.replace(entity, sign);
    }
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if words.is_empty() {
        return None;
    }
    if words.chars().count() <= max {
        return Some(words);
    }
    let cut: String = words.chars().take(max).collect();
    let end = cut.rfind(' ').unwrap_or(cut.len());
    Some(format!(
        "{}\u{2026}",
        cut[..end].trim_end_matches([',', '.', ' '])
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feed_text_loses_its_markup() {
        let html = "<p>One&nbsp;&amp; two</p><script>var a = '<b>';</script><br/>three &lt;b&gt;";
        assert_eq!(plain(html, 100).as_deref(), Some("One & two three <b>"));
        assert_eq!(plain("<img src=x>", 100), None);
        assert_eq!(plain("unclosed <b", 100).as_deref(), Some("unclosed"));
        assert_eq!(
            plain("one two three", 9).as_deref(),
            Some("one two\u{2026}")
        );
    }

    #[tokio::test]
    async fn feeds_never_reach_into_the_network_behind_the_server() {
        let client = WidgetClient::new().unwrap();
        for url in [
            "http://127.0.0.1/feed",
            "http://10.0.0.1/feed",
            "http://192.168.1.1/feed",
            "http://169.254.169.254/latest",
            "http://[::1]/feed",
            "http://[::ffff:10.0.0.1]/feed",
            "http://[fd00::1]/feed",
            "http://2130706433/feed",
            "http://localhost/feed",
            "file:///etc/passwd",
            "nonsense",
        ] {
            let e = client.feed(url).await.unwrap_err();
            assert_eq!(e.status(), 400, "{url}");
        }
    }

    #[tokio::test]
    async fn an_old_answer_stands_in_for_a_failed_one() {
        let client = WidgetClient::new().unwrap();
        let ask = |ok: bool| async move {
            if ok {
                Ok(1)
            } else {
                Err(ApiError::bad_gateway("down"))
            }
        };
        let get = |ok| client.cached("k".to_owned(), Duration::ZERO, ask(ok));
        assert!(get(false).await.is_err());
        assert_eq!(get(true).await.unwrap(), 1);
        assert_eq!(get(false).await.unwrap(), 1);
    }
}
