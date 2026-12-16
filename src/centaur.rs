use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::{TimeZone, Utc};
use reqwest::Client;
use serde::de::DeserializeOwned;
use tokio::sync::RwLock;

use crate::models::{
    AssetInfo, AssetThesis, CentaurEnvelope, CentaurOpenPosition, CentaurPosition,
    DirectionFilter, PerformanceWindow, RankedTrader, RankingMetric, RawAssetThesesData,
    RawRankingRow, RawTraderDirectoryRow, ResultsData,
};

struct CacheEntry {
    expires_at: Instant,
    body: String,
}

#[derive(Clone)]
pub struct CentaurClient {
    http: Client,
    base_url: String,
    api_key: Arc<std::sync::RwLock<Option<String>>>,
    cache: Arc<RwLock<HashMap<String, CacheEntry>>>,
}

fn is_valid_key(k: &str) -> bool {
    let t = k.trim();
    t.len() > 8 && t != "your_centaur_api_key_here"
}

impl CentaurClient {
    pub fn new(base_url: String, api_key: Option<String>) -> Self {
        let builder = Client::builder()
            .connect_timeout(Duration::from_secs(15))
            .timeout(Duration::from_secs(45))
            .user_agent("CentaurCurve-Rust/1.0");
        #[cfg(windows)]
        let builder = builder.local_address(std::net::IpAddr::V4(std::net::Ipv4Addr::UNSPECIFIED));
        let http = builder.build().expect("failed to build reqwest client");

        let cleaned = api_key.and_then(|k| {
            let t = k.trim().to_string();
            if is_valid_key(&t) {
                Some(t)
            } else {
                None
            }
        });

        Self {
            http,
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: Arc::new(std::sync::RwLock::new(cleaned)),
            cache: Arc::new(RwLock::new(HashMap::new())),
        }
    }

    pub fn has_live_key(&self) -> bool {
        self.api_key
            .read()
            .ok()
            .and_then(|g| g.as_deref().map(is_valid_key))
            .unwrap_or(false)
    }

    pub fn key_hint(&self) -> Option<String> {
        self.api_key.read().ok().and_then(|g| {
            g.as_deref().filter(|k| is_valid_key(k)).map(|k| {
                let tail: String = k
                    .chars()
                    .rev()
                    .take(4)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
                format!("••••{tail}")
            })
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub async fn set_api_key(&self, new_key: Option<String>) {
        let cleaned = new_key.and_then(|k| {
            let t = k.trim().to_string();
            if is_valid_key(&t) {
                Some(t)
            } else {
                None
            }
        });
        if let Ok(mut guard) = self.api_key.write() {
            *guard = cleaned;
        }
        self.cache.write().await.clear();
    }

    async fn get_json<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
        ttl_secs: u64,
    ) -> Result<T, String> {
        let api_key = self
            .api_key
            .read()
            .ok()
            .and_then(|g| g.clone())
            .ok_or_else(|| "Missing CENTAUR_API_KEY".to_string())?;

        let mut url = reqwest::Url::parse(&format!("{}{}", self.base_url, path))
            .map_err(|e| format!("Invalid URL: {e}"))?;
        {
            let mut pairs = url.query_pairs_mut();
            for (k, v) in query {
                if !v.is_empty() {
                    pairs.append_pair(k, v);
                }
            }
        }
        let cache_key = url.as_str().to_string();

        // Check in-memory TTL cache (keep stale body as resilient fallback if network fails)
        let mut stale_body: Option<String> = None;
        if ttl_secs > 0 {
            let guard = self.cache.read().await;
            if let Some(entry) = guard.get(&cache_key) {
                if entry.expires_at > Instant::now() {
                    if let Ok(parsed) = serde_json::from_str::<CentaurEnvelope<T>>(&entry.body) {
                        return Ok(parsed.data);
                    }
                }
                stale_body = Some(entry.body.clone());
            }
        }

        let backoffs = [Duration::from_millis(350), Duration::from_millis(900)];
        let mut last_err: Option<String> = None;
        let mut resp_text: Option<String> = None;

        for attempt in 0..3 {
            if attempt > 0 {
                tokio::time::sleep(backoffs[attempt - 1]).await;
            }
            let send_res = self
                .http
                .get(url.clone())
                .header("x-api-key", &api_key)
                .header("Accept", "application/json")
                .send()
                .await;

            let resp = match send_res {
                Ok(r) => r,
                Err(e) => {
                    last_err = Some(format!("Network error calling Centaur {path}: {e}"));
                    continue;
                }
            };

            let status = resp.status();
            let text = match resp.text().await {
                Ok(t) => t,
                Err(e) => {
                    last_err = Some(format!("Failed reading Centaur response on {path}: {e}"));
                    continue;
                }
            };

            if status == reqwest::StatusCode::TOO_MANY_REQUESTS || status.is_server_error() {
                let snippet: String = text.chars().take(240).collect();
                last_err = Some(format!("Centaur API {status} on {path}: {snippet}"));
                continue;
            }

            if !status.is_success() {
                let snippet: String = text.chars().take(240).collect();
                return Err(format!("Centaur API {status} on {path}: {snippet}"));
            }

            resp_text = Some(text);
            break;
        }

        let text = match resp_text {
            Some(t) => t,
            None => {
                if let Some(stale) = stale_body {
                    if let Ok(parsed) = serde_json::from_str::<CentaurEnvelope<T>>(&stale) {
                        return Ok(parsed.data);
                    }
                }
                return Err(last_err.unwrap_or_else(|| format!("Centaur request failed on {path}")));
            }
        };

        let envelope: CentaurEnvelope<T> = serde_json::from_str(&text)
            .map_err(|e| format!("Failed parsing Centaur JSON on {path}: {e}"))?;

        if ttl_secs > 0 {
            let mut guard = self.cache.write().await;
            if guard.len() > 250 {
                let now = Instant::now();
                let stale_cutoff = Duration::from_secs(1800);
                guard.retain(|_, v| {
                    v.expires_at + stale_cutoff > now
                });
                if guard.len() > 250 {
                    guard.clear();
                }
            }
            guard.insert(
                cache_key,
                CacheEntry {
                    expires_at: Instant::now() + Duration::from_secs(ttl_secs),
                    body: text,
                },
            );
        }

        Ok(envelope.data)
    }

    pub async fn fetch_ranked_traders(
        &self,
        metric: RankingMetric,
        window: PerformanceWindow,
        direction: DirectionFilter,
        min_positions: i64,
        limit: i64,
    ) -> Result<Vec<RankedTrader>, String> {
        let mut query = vec![
            ("metric", metric.as_api_str().to_string()),
            ("limit", limit.to_string()),
            ("minPositions", min_positions.to_string()),
        ];

        if metric != RankingMetric::PositionCount {
            query.push(("timeBasedPerformanceWindow", window.as_api_str().to_string()));
        }
        match direction {
            DirectionFilter::Long => query.push(("direction", "long".to_string())),
            DirectionFilter::Short => query.push(("direction", "short".to_string())),
            DirectionFilter::All => {}
        }

        let data: ResultsData<RawRankingRow> =
            self.get_json("/traders/rankings", &query, 180).await?;

        if data.results.is_empty() {
            return Ok(Vec::new());
        }

        let ids: Vec<i64> = data.results.iter().map(|r| r.trader_id).collect();
        let directory = self.fetch_traders_by_ids(&ids).await?;

        let ranked = data
            .results
            .into_iter()
            .map(|r| {
                let info = directory.get(&r.trader_id);
                let perf = r.time_based_performance;
                let handle = info.and_then(|i| {
                    i.source
                        .as_ref()
                        .and_then(|s| s.handle.clone().or_else(|| s.username.clone()))
                        .or_else(|| i.slug.clone())
                });

                RankedTrader {
                    trader_id: r.trader_id,
                    rank: r.rank,
                    name: info
                        .map(|i| i.name.clone())
                        .filter(|n| !n.is_empty())
                        .unwrap_or_else(|| format!("Trader #{}", r.trader_id)),
                    slug: info.and_then(|i| i.slug.clone()),
                    avatar_url: info.and_then(|i| {
                        i.avatar_url
                            .clone()
                            .or_else(|| i.source.as_ref().and_then(|s| s.avatar_url.clone()))
                    }),
                    platform: info.and_then(|i| i.source.as_ref().and_then(|s| s.platform.clone())),
                    handle,
                    metric_value: r.metric_value,
                    position_count: r.position_count,
                    event_count: r.event_count,
                    win_rate_percentage: perf.as_ref().and_then(|p| p.win_rate_percentage),
                    average_return_percentage: perf
                        .as_ref()
                        .and_then(|p| p.average_return_percentage),
                    median_return_percentage: perf
                        .as_ref()
                        .and_then(|p| p.median_return_percentage),
                    sharpe_ratio: perf.as_ref().and_then(|p| p.sharpe_ratio),
                    scored_positions_count: perf
                        .as_ref()
                        .map(|p| {
                            p.coverage
                                .as_ref()
                                .map(|c| c.scored_positions_count)
                                .unwrap_or(p.positions_count)
                        })
                        .unwrap_or(r.position_count),
                }
            })
            .collect();

        Ok(ranked)
    }

    pub async fn search_traders(&self, search: &str, limit: i64) -> Result<Vec<RankedTrader>, String> {
        let query = vec![
            ("search", search.to_string()),
            ("limit", limit.to_string()),
        ];
        let data: ResultsData<RawTraderDirectoryRow> =
            self.get_json("/traders", &query, 120).await?;

        Ok(data
            .results
            .into_iter()
            .enumerate()
            .map(|(idx, row)| {
                let handle = row
                    .source
                    .as_ref()
                    .and_then(|s| s.handle.clone().or_else(|| s.username.clone()))
                    .or_else(|| row.slug.clone());
                RankedTrader {
                    trader_id: row.id,
                    rank: (idx + 1) as i64,
                    name: if row.name.is_empty() {
                        format!("Trader #{}", row.id)
                    } else {
                        row.name
                    },
                    slug: row.slug,
                    avatar_url: row
                        .avatar_url
                        .or_else(|| row.source.as_ref().and_then(|s| s.avatar_url.clone())),
                    platform: row.source.and_then(|s| s.platform),
                    handle,
                    metric_value: None,
                    position_count: 0,
                    event_count: 0,
                    win_rate_percentage: None,
                    average_return_percentage: None,
                    median_return_percentage: None,
                    sharpe_ratio: None,
                    scored_positions_count: 0,
                }
            })
            .collect())
    }

    pub async fn fetch_traders_by_ids(
        &self,
        trader_ids: &[i64],
    ) -> Result<HashMap<i64, RawTraderDirectoryRow>, String> {
        let unique: Vec<i64> = trader_ids
            .iter()
            .copied()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let mut map = HashMap::new();

        for chunk in unique.chunks(150) {
            let joined = chunk
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let query = vec![("traderIds", joined), ("limit", "200".to_string())];
            let data: ResultsData<RawTraderDirectoryRow> =
                self.get_json("/traders", &query, 300).await?;
            for row in data.results {
                map.insert(row.id, row);
            }
        }
        Ok(map)
    }

    pub async fn fetch_basket_positions(
        &self,
        trader_ids: &[i64],
        max_pages: usize,
    ) -> Result<Vec<CentaurPosition>, String> {
        if trader_ids.is_empty() {
            return Ok(Vec::new());
        }
        let joined = trader_ids
            .iter()
            .take(150)
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");

        let mut all = Vec::new();
        let mut cursor: Option<String> = None;

        for _ in 0..max_pages {
            let mut query = vec![("traderIds", joined.clone()), ("limit", "200".to_string())];
            if let Some(ref c) = cursor {
                query.push(("cursor", c.clone()));
            }
            let data: ResultsData<CentaurPosition> =
                self.get_json("/positions", &query, 120).await?;
            all.extend(data.results);

            match data.meta {
                Some(m) if m.has_more && m.next_cursor.is_some() => {
                    cursor = m.next_cursor;
                }
                _ => break,
            }
        }
        Ok(all)
    }

    pub async fn fetch_basket_open_positions(
        &self,
        trader_ids: &[i64],
    ) -> Result<Vec<CentaurOpenPosition>, String> {
        if trader_ids.is_empty() {
            return Ok(Vec::new());
        }
        let joined = trader_ids
            .iter()
            .take(150)
            .map(|id| id.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let query = vec![("traderIds", joined), ("limit", "200".to_string())];
        let data: ResultsData<CentaurOpenPosition> =
            self.get_json("/positions/open", &query, 60).await?;
        Ok(data.results)
    }

    pub async fn fetch_assets_by_ids(
        &self,
        asset_ids: &[i64],
    ) -> Result<HashMap<i64, AssetInfo>, String> {
        let unique: Vec<i64> = asset_ids
            .iter()
            .copied()
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        let mut map = HashMap::new();

        for chunk in unique.chunks(150) {
            let joined = chunk
                .iter()
                .map(|id| id.to_string())
                .collect::<Vec<_>>()
                .join(",");
            let query = vec![("assetIds", joined), ("limit", "200".to_string())];
            let data: ResultsData<AssetInfo> = self.get_json("/assets", &query, 600).await?;
            for row in data.results {
                map.insert(row.id, row);
            }
        }
        Ok(map)
    }

    pub async fn fetch_asset_theses(
        &self,
        asset_id: i64,
        limit: i64,
    ) -> Result<Vec<AssetThesis>, String> {
        let path = format!("/assets/{asset_id}/theses");
        let query = vec![("limit", limit.to_string())];
        let data: RawAssetThesesData = self.get_json(&path, &query, 300).await?;
        Ok(data.theses)
    }

    /// Fetches BTCUSDT daily close prices from Binance public REST API
    /// for the Strategy vs. BTC Buy & Hold benchmark overlay.
    pub async fn fetch_btc_daily_closes(&self, days: usize) -> BTreeMap<String, f64> {
        let mut map = BTreeMap::new();
        let url = format!(
            "https://api.binance.com/api/v3/klines?symbol=BTCUSDT&interval=1d&limit={}",
            days.min(365)
        );

        let Ok(resp) = self.http.get(url).send().await else {
            return map;
        };
        if !resp.status().is_success() {
            return map;
        }
        let Ok(rows) = resp.json::<Vec<Vec<serde_json::Value>>>().await else {
            return map;
        };

        for row in rows {
            if row.len() >= 5 {
                let ts_ms = row[0].as_i64();
                let close = row[4]
                    .as_str()
                    .and_then(|s| s.parse::<f64>().ok())
                    .or_else(|| row[4].as_f64());

                if let (Some(ms), Some(price)) = (ts_ms, close) {
                    if let Some(dt) = Utc.timestamp_millis_opt(ms).single() {
                        map.insert(dt.format("%Y-%m-%d").to_string(), price);
                    }
                }
            }
        }
        map
    }
}
