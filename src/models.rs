use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RankingMetric {
    SharpeRatio,
    WinRate,
    AvgReturn,
    MedianReturn,
    PositionCount,
}

impl RankingMetric {
    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::SharpeRatio => "sharpe_ratio",
            Self::WinRate => "win_rate",
            Self::AvgReturn => "avg_return",
            Self::MedianReturn => "median_return",
            Self::PositionCount => "position_count",
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s {
            "win_rate" => Self::WinRate,
            "avg_return" => Self::AvgReturn,
            "median_return" => Self::MedianReturn,
            "position_count" => Self::PositionCount,
            _ => Self::SharpeRatio,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PerformanceWindow {
    #[serde(rename = "1D")]
    D1,
    #[serde(rename = "7D")]
    D7,
    #[serde(rename = "30D")]
    D30,
}

impl PerformanceWindow {
    pub fn as_api_str(self) -> &'static str {
        match self {
            Self::D1 => "1D",
            Self::D7 => "7D",
            Self::D30 => "30D",
        }
    }

    pub fn days(self) -> i64 {
        match self {
            Self::D1 => 1,
            Self::D7 => 7,
            Self::D30 => 30,
        }
    }

    pub fn from_str_lossy(s: &str) -> Self {
        match s.to_uppercase().as_str() {
            "1D" => Self::D1,
            "7D" => Self::D7,
            _ => Self::D30,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DirectionFilter {
    All,
    Long,
    Short,
}

impl DirectionFilter {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "long" => Self::Long,
            "short" => Self::Short,
            _ => Self::All,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AssetClassFilter {
    All,
    Crypto,
    Equities,
    Macro,
}

impl AssetClassFilter {
    pub fn from_str_lossy(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "crypto" => Self::Crypto,
            "equities" => Self::Equities,
            "macro" => Self::Macro,
            _ => Self::All,
        }
    }
}

// ============================================================
// Centaur REST v2 API Wire Types
// ============================================================

#[derive(Debug, Deserialize)]
pub struct CentaurEnvelope<T> {
    pub data: T,
}

#[derive(Debug, Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub struct ResultsData<T> {
    #[serde(default)]
    pub results: Vec<T>,
    #[serde(default)]
    pub meta: Option<PaginationMeta>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PaginationMeta {
    #[serde(default)]
    pub has_more: bool,
    #[serde(default)]
    pub next_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawRankingRow {
    pub trader_id: i64,
    pub rank: i64,
    #[serde(default)]
    pub metric_value: Option<f64>,
    #[serde(default)]
    pub event_count: i64,
    #[serde(default)]
    pub position_count: i64,
    #[serde(default)]
    pub time_based_performance: Option<RawRankingPerf>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawRankingPerf {
    #[serde(default)]
    pub average_return_percentage: Option<f64>,
    #[serde(default)]
    pub median_return_percentage: Option<f64>,
    #[serde(default)]
    pub win_rate_percentage: Option<f64>,
    #[serde(default)]
    pub sharpe_ratio: Option<f64>,
    #[serde(default)]
    pub positions_count: i64,
    #[serde(default)]
    pub coverage: Option<RawCoverage>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawCoverage {
    #[serde(default)]
    pub scored_positions_count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawTraderDirectoryRow {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default, alias = "imageUrl", alias = "profileImageUrl", alias = "pfpUrl")]
    pub avatar_url: Option<String>,
    #[serde(default)]
    pub source: Option<RawSourceIdentity>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawSourceIdentity {
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub handle: Option<String>,
    #[serde(default)]
    pub username: Option<String>,
    #[serde(default, alias = "profileImageUrl", alias = "imageUrl")]
    pub avatar_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CentaurPosition {
    pub id: i64,
    pub direction: String,
    pub open_at: String,
    #[serde(default)]
    pub open_price: Option<f64>,
    #[serde(default)]
    pub quote_symbol: Option<String>,
    pub trader_id: i64,
    pub asset_id: i64,
    #[serde(default)]
    pub time_based_performances: Option<PositionTimeBasedPerformances>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PositionTimeBasedPerformances {
    #[serde(rename = "1D", default)]
    pub d1: Option<PositionWindowPerf>,
    #[serde(rename = "7D", default)]
    pub d7: Option<PositionWindowPerf>,
    #[serde(rename = "30D", default)]
    pub d30: Option<PositionWindowPerf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PositionWindowPerf {
    #[serde(default)]
    pub return_percentage: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CentaurOpenPosition {
    pub id: i64,
    pub direction: String,
    pub open_at: String,
    #[serde(default)]
    pub open_price: Option<f64>,
    #[serde(default)]
    pub quote_symbol: Option<String>,
    #[serde(default)]
    pub current_price: Option<f64>,
    #[serde(default)]
    pub current_return_percentage: Option<f64>,
    pub trader_id: i64,
    pub asset_id: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetInfo {
    pub id: i64,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub symbol: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default, alias = "iconUrl", alias = "imageUrl", alias = "logo")]
    pub logo_url: Option<String>,
    #[serde(default)]
    pub asset_class: Option<String>,
    #[serde(default)]
    pub resolved_asset_class: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawAssetThesesData {
    #[serde(default)]
    pub theses: Vec<AssetThesis>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetThesis {
    #[serde(default)]
    pub id: serde_json::Value,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub statement: String,
    #[serde(default)]
    pub side: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub horizon: Option<String>,
    #[serde(default)]
    pub must_be_true: Option<String>,
    #[serde(default)]
    pub wrong_if: Option<String>,
    #[serde(default)]
    pub backer_count: i64,
    #[serde(default)]
    pub importance: Option<f64>,
}

// ============================================================
// Application & Simulation Response Types
// ============================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedTrader {
    pub trader_id: i64,
    pub rank: i64,
    pub name: String,
    pub slug: Option<String>,
    pub avatar_url: Option<String>,
    pub platform: Option<String>,
    pub handle: Option<String>,
    pub metric_value: Option<f64>,
    pub position_count: i64,
    pub event_count: i64,
    pub win_rate_percentage: Option<f64>,
    pub average_return_percentage: Option<f64>,
    pub median_return_percentage: Option<f64>,
    pub sharpe_ratio: Option<f64>,
    pub scored_positions_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationConfig {
    pub trader_ids: Vec<i64>,
    pub direction: DirectionFilter,
    pub asset_class: AssetClassFilter,
    pub horizon: PerformanceWindow,
    pub initial_capital: f64,
    pub position_size_pct: f64,
    pub compounding: bool,
    pub stop_loss_pct: Option<f64>,
    pub min_confluence: usize,
    pub confluence_window_hours: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EquityPoint {
    pub date: String,
    pub strategy_equity: f64,
    pub strategy_return_pct: f64,
    pub btc_equity: Option<f64>,
    pub btc_return_pct: Option<f64>,
    pub drawdown_pct: f64,
    pub trades_settled: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExecutedTrade {
    pub id: String,
    pub asset_id: i64,
    pub asset_symbol: String,
    pub asset_name: String,
    pub asset_class: String,
    pub asset_logo_url: Option<String>,
    pub direction: String,
    pub entry_date: String,
    pub exit_date: String,
    pub open_price: Option<f64>,
    pub raw_return_pct: f64,
    pub applied_return_pct: f64,
    pub pnl_usd: f64,
    pub equity_after: f64,
    pub trader_ids: Vec<i64>,
    pub trader_names: Vec<String>,
    pub trader_avatars: Vec<Option<String>>,
    pub confluence_count: usize,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnrichedOpenPosition {
    pub id: i64,
    pub asset_id: i64,
    pub asset_symbol: String,
    pub asset_name: String,
    pub asset_class: String,
    pub asset_logo_url: Option<String>,
    pub direction: String,
    pub trader_id: i64,
    pub trader_name: String,
    pub trader_avatar_url: Option<String>,
    pub open_at: String,
    pub open_price: Option<f64>,
    pub current_price: Option<f64>,
    pub current_return_percentage: Option<f64>,
    pub quote_symbol: Option<String>,
    pub confluence_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraderAttribution {
    pub trader_id: i64,
    pub name: String,
    pub avatar_url: Option<String>,
    pub trades: usize,
    pub wins: usize,
    pub win_rate_pct: f64,
    pub total_pnl_usd: f64,
    pub avg_return_pct: f64,
    pub best_call: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveConfluenceAlert {
    pub asset_id: i64,
    pub asset_symbol: String,
    pub asset_name: String,
    pub asset_logo_url: Option<String>,
    pub direction: String,
    pub trader_count: usize,
    pub trader_names: Vec<String>,
    pub avg_open_return_pct: Option<f64>,
    pub latest_open_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationStats {
    pub final_equity: f64,
    pub total_return_pct: f64,
    pub btc_return_pct: Option<f64>,
    pub alpha_vs_btc_pct: Option<f64>,
    pub max_drawdown_pct: f64,
    pub win_rate_pct: f64,
    pub profit_factor: Option<f64>,
    pub avg_return_per_trade_pct: f64,
    pub avg_win_pct: f64,
    pub avg_loss_pct: f64,
    pub sharpe_estimate: Option<f64>,
    pub total_trades: usize,
    pub settled_trades: usize,
    pub open_mtm_trades: usize,
    pub open_positions_count: usize,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SimulationResult {
    pub mode: String,
    pub config: SimulationConfig,
    pub traders: Vec<RankedTrader>,
    pub stats: SimulationStats,
    pub curve: Vec<EquityPoint>,
    pub trades: Vec<ExecutedTrade>,
    pub open_positions: Vec<EnrichedOpenPosition>,
    pub attribution: Vec<TraderAttribution>,
    pub live_confluence: Vec<LiveConfluenceAlert>,
    pub generated_at: String,
}
