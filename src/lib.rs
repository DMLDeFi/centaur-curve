pub mod centaur;
pub mod chart;
pub mod demo;
pub mod models;
pub mod simulator;

use std::collections::HashSet;
use std::env;

use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::{Html, IntoResponse},
    routing::{get, post},
    Json, Router,
};
use serde::{Deserialize, Serialize};
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;

use crate::centaur::CentaurClient;
use crate::models::{
    AssetClassFilter, DirectionFilter, PerformanceWindow, RankedTrader, RankingMetric,
    SimulationConfig, SimulationResult,
};
use crate::simulator::run_equity_simulation;

const INDEX_HTML: &str = include_str!("../static/index.html");

#[derive(Clone)]
pub struct AppState {
    pub centaur: CentaurClient,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RankingsQuery {
    metric: Option<String>,
    window: Option<String>,
    direction: Option<String>,
    min_positions: Option<i64>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct SearchQuery {
    q: Option<String>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SimulateQuery {
    trader_ids: Option<String>,
    direction: Option<String>,
    asset_class: Option<String>,
    horizon: Option<String>,
    initial_capital: Option<f64>,
    position_size_pct: Option<f64>,
    compounding: Option<String>,
    stop_loss_pct: Option<String>,
    min_confluence: Option<usize>,
    confluence_window_hours: Option<i64>,
    show_btc: Option<String>,
    theme: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ApiKeyPayload {
    api_key: Option<String>,
    persist_to_env: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ThesesQuery {
    asset_id: i64,
    limit: Option<i64>,
}

#[derive(Serialize)]
struct ErrorBody {
    error: String,
}

fn err_json(status: StatusCode, msg: impl Into<String>) -> impl IntoResponse {
    (status, Json(ErrorBody { error: msg.into() }))
}

async fn index_handler() -> impl IntoResponse {
    (
        [
            (header::CACHE_CONTROL, "no-store, no-cache, must-revalidate"),
            (header::PRAGMA, "no-cache"),
        ],
        Html(INDEX_HTML),
    )
}

async fn health_handler(State(state): State<AppState>) -> impl IntoResponse {
    let live = state.centaur.has_live_key();
    Json(serde_json::json!({
        "status": "ok",
        "mode": if live { "live" } else { "preview" },
        "hasLiveKey": live,
        "keyHint": state.centaur.key_hint(),
        "baseUrl": state.centaur.base_url(),
        "engine": "centaur-curve-rust"
    }))
}

fn persist_api_key_to_env(api_key: Option<&str>) -> Result<(), String> {
    let existing = std::fs::read_to_string(".env").unwrap_or_default();
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|l| !l.trim_start().starts_with("CENTAUR_API_KEY="))
        .map(|l| l.to_string())
        .collect();
    if let Some(key) = api_key {
        lines.insert(0, format!("CENTAUR_API_KEY={key}"));
    }
    let mut out = lines.join("\n");
    if !out.is_empty() {
        out.push('\n');
    }
    std::fs::write(".env", out).map_err(|e| format!("Failed writing .env: {e}"))
}

async fn update_api_key_handler(
    State(state): State<AppState>,
    Json(payload): Json<ApiKeyPayload>,
) -> impl IntoResponse {
    let cleaned = payload
        .api_key
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());

    state.centaur.set_api_key(cleaned.clone()).await;

    if payload.persist_to_env.unwrap_or(false) {
        if let Err(e) = persist_api_key_to_env(cleaned.as_deref()) {
            return err_json(StatusCode::INTERNAL_SERVER_ERROR, e).into_response();
        }
    }

    let live = state.centaur.has_live_key();
    Json(serde_json::json!({
        "status": "ok",
        "mode": if live { "live" } else { "preview" },
        "hasLiveKey": live,
        "keyHint": state.centaur.key_hint(),
        "baseUrl": state.centaur.base_url(),
    }))
    .into_response()
}

async fn rankings_handler(
    State(state): State<AppState>,
    Query(q): Query<RankingsQuery>,
) -> impl IntoResponse {
    let metric = RankingMetric::from_str_lossy(q.metric.as_deref().unwrap_or("sharpe_ratio"));
    let window = PerformanceWindow::from_str_lossy(q.window.as_deref().unwrap_or("30D"));
    let direction = DirectionFilter::from_str_lossy(q.direction.as_deref().unwrap_or("all"));
    let min_positions = q.min_positions.unwrap_or(5).clamp(1, 50);
    let limit = q.limit.unwrap_or(30).clamp(5, 50);

    if !state.centaur.has_live_key() {
        let mut traders = demo::preview_traders();
        traders.sort_by(|a, b| {
            let av = match metric {
                RankingMetric::WinRate => a.win_rate_percentage.unwrap_or(-999.0),
                RankingMetric::AvgReturn => a.average_return_percentage.unwrap_or(-999.0),
                RankingMetric::MedianReturn => a.median_return_percentage.unwrap_or(-999.0),
                RankingMetric::PositionCount => a.position_count as f64,
                RankingMetric::SharpeRatio => a.sharpe_ratio.unwrap_or(-999.0),
            };
            let bv = match metric {
                RankingMetric::WinRate => b.win_rate_percentage.unwrap_or(-999.0),
                RankingMetric::AvgReturn => b.average_return_percentage.unwrap_or(-999.0),
                RankingMetric::MedianReturn => b.median_return_percentage.unwrap_or(-999.0),
                RankingMetric::PositionCount => b.position_count as f64,
                RankingMetric::SharpeRatio => b.sharpe_ratio.unwrap_or(-999.0),
            };
            bv.partial_cmp(&av).unwrap_or(std::cmp::Ordering::Equal)
        });
        for (idx, t) in traders.iter_mut().enumerate() {
            t.rank = (idx + 1) as i64;
        }
        return Json(serde_json::json!({
            "mode": "preview",
            "metric": metric.as_api_str(),
            "window": window.as_api_str(),
            "traders": traders
        }))
        .into_response();
    }

    match state
        .centaur
        .fetch_ranked_traders(metric, window, direction, min_positions, limit)
        .await
    {
        Ok(traders) => Json(serde_json::json!({
            "mode": "live",
            "metric": metric.as_api_str(),
            "window": window.as_api_str(),
            "traders": traders
        }))
        .into_response(),
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e).into_response(),
    }
}

async fn search_traders_handler(
    State(state): State<AppState>,
    Query(q): Query<SearchQuery>,
) -> impl IntoResponse {
    let query = q.q.unwrap_or_default().trim().to_string();
    let limit = q.limit.unwrap_or(15).clamp(1, 30);

    if query.is_empty() {
        return Json(serde_json::json!({ "traders": [] })).into_response();
    }

    if !state.centaur.has_live_key() {
        let ql = query.to_lowercase();
        let matched: Vec<RankedTrader> = demo::preview_traders()
            .into_iter()
            .filter(|t| {
                t.name.to_lowercase().contains(&ql)
                    || t.handle
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .contains(&ql)
            })
            .collect();
        return Json(serde_json::json!({ "mode": "preview", "traders": matched })).into_response();
    }

    match state.centaur.search_traders(&query, limit).await {
        Ok(traders) => {
            Json(serde_json::json!({ "mode": "live", "traders": traders })).into_response()
        }
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e).into_response(),
    }
}

async fn theses_handler(
    State(state): State<AppState>,
    Query(q): Query<ThesesQuery>,
) -> impl IntoResponse {
    let limit = q.limit.unwrap_or(4).clamp(1, 10);

    if !state.centaur.has_live_key() {
        return Json(serde_json::json!({
            "mode": "preview",
            "assetId": q.asset_id,
            "theses": demo::preview_theses(q.asset_id)
        }))
        .into_response();
    }

    match state.centaur.fetch_asset_theses(q.asset_id, limit).await {
        Ok(theses) => Json(serde_json::json!({
            "mode": "live",
            "assetId": q.asset_id,
            "theses": theses
        }))
        .into_response(),
        Err(e) => err_json(StatusCode::BAD_GATEWAY, e).into_response(),
    }
}

async fn execute_simulation(
    state: &AppState,
    q: &SimulateQuery,
) -> Result<(SimulationResult, bool), (StatusCode, String)> {
    let raw_ids = q.trader_ids.as_deref().unwrap_or("");
    let trader_ids: Vec<i64> = raw_ids
        .split(',')
        .filter_map(|s| s.trim().parse::<i64>().ok())
        .filter(|&id| id > 0)
        .take(25)
        .collect();

    if trader_ids.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            "Provide at least one trader ID via ?traderIds=...".to_string(),
        ));
    }

    let stop_loss_pct = q.stop_loss_pct.as_deref().and_then(|s| {
        if s.eq_ignore_ascii_case("none") || s.is_empty() {
            None
        } else {
            s.parse::<f64>().ok().filter(|&v| v > 0.0).map(|v| v.min(95.0))
        }
    });

    let show_btc = q.show_btc.as_deref() != Some("false");

    let config = SimulationConfig {
        trader_ids: trader_ids.clone(),
        direction: DirectionFilter::from_str_lossy(q.direction.as_deref().unwrap_or("all")),
        asset_class: AssetClassFilter::from_str_lossy(q.asset_class.as_deref().unwrap_or("all")),
        horizon: PerformanceWindow::from_str_lossy(q.horizon.as_deref().unwrap_or("30D")),
        initial_capital: q
            .initial_capital
            .unwrap_or(10_000.0)
            .clamp(100.0, 10_000_000.0),
        position_size_pct: q.position_size_pct.unwrap_or(15.0).clamp(1.0, 100.0),
        compounding: q.compounding.as_deref() != Some("false"),
        stop_loss_pct,
        min_confluence: q.min_confluence.unwrap_or(1).clamp(1, trader_ids.len()),
        confluence_window_hours: q.confluence_window_hours.unwrap_or(48).clamp(6, 168),
    };

    if !state.centaur.has_live_key() {
        let id_set: HashSet<i64> = trader_ids.iter().copied().collect();
        let traders: Vec<RankedTrader> = demo::preview_traders()
            .into_iter()
            .filter(|t| id_set.contains(&t.trader_id))
            .collect();
        let positions = demo::preview_positions(&trader_ids);
        let open_positions = demo::preview_open_positions(&trader_ids);
        let assets = demo::preview_assets();
        let btc_closes = demo::preview_btc_closes(95);

        let result = run_equity_simulation(
            "preview",
            config,
            traders,
            &positions,
            &open_positions,
            &assets,
            &btc_closes,
        );
        return Ok((result, show_btc));
    }

    let (pos_res, open_res, traders_res, btc_closes) = tokio::join!(
        state.centaur.fetch_basket_positions(&trader_ids, 3),
        state.centaur.fetch_basket_open_positions(&trader_ids),
        state.centaur.fetch_traders_by_ids(&trader_ids),
        state.centaur.fetch_btc_daily_closes(120),
    );

    let positions = pos_res.map_err(|e| (StatusCode::BAD_GATEWAY, e))?;
    let open_positions = open_res.map_err(|e| (StatusCode::BAD_GATEWAY, e))?;
    let trader_map = traders_res.map_err(|e| (StatusCode::BAD_GATEWAY, e))?;

    let mut asset_ids: Vec<i64> = positions
        .iter()
        .map(|p| p.asset_id)
        .chain(open_positions.iter().map(|p| p.asset_id))
        .collect();
    asset_ids.sort_unstable();
    asset_ids.dedup();

    let assets = if asset_ids.is_empty() {
        std::collections::HashMap::new()
    } else {
        state
            .centaur
            .fetch_assets_by_ids(&asset_ids)
            .await
            .map_err(|e| (StatusCode::BAD_GATEWAY, e))?
    };

    let traders: Vec<RankedTrader> = trader_ids
        .iter()
        .enumerate()
        .map(|(idx, &id)| {
            let info = trader_map.get(&id);
            RankedTrader {
                trader_id: id,
                rank: (idx + 1) as i64,
                name: info
                    .map(|i| i.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| format!("Trader #{id}")),
                slug: info.and_then(|i| i.slug.clone()),
                avatar_url: info.and_then(|i| {
                    i.avatar_url
                        .clone()
                        .or_else(|| i.source.as_ref().and_then(|s| s.avatar_url.clone()))
                }),
                platform: info.and_then(|i| i.source.as_ref().and_then(|s| s.platform.clone())),
                handle: info.and_then(|i| {
                    i.source
                        .as_ref()
                        .and_then(|s| s.handle.clone().or_else(|| s.username.clone()))
                        .or_else(|| i.slug.clone())
                }),
                metric_value: None,
                position_count: positions.iter().filter(|p| p.trader_id == id).count() as i64,
                event_count: 0,
                win_rate_percentage: None,
                average_return_percentage: None,
                median_return_percentage: None,
                sharpe_ratio: None,
                scored_positions_count: 0,
            }
        })
        .collect();

    let result = run_equity_simulation(
        "live",
        config,
        traders,
        &positions,
        &open_positions,
        &assets,
        &btc_closes,
    );

    Ok((result, show_btc))
}

async fn simulate_handler(
    State(state): State<AppState>,
    Query(q): Query<SimulateQuery>,
) -> impl IntoResponse {
    match execute_simulation(&state, &q).await {
        Ok((result, show_btc)) => {
            let equity_svg =
                chart::render_equity_svg(&result.curve, result.config.initial_capital, show_btc);
            Json(serde_json::json!({
                "mode": result.mode,
                "config": result.config,
                "traders": result.traders,
                "stats": result.stats,
                "curve": result.curve,
                "trades": result.trades,
                "openPositions": result.open_positions,
                "attribution": result.attribution,
                "liveConfluence": result.live_confluence,
                "equitySvg": equity_svg,
                "generatedAt": result.generated_at,
            }))
            .into_response()
        }
        Err((status, msg)) => err_json(status, msg).into_response(),
    }
}

async fn card_svg_handler(
    State(state): State<AppState>,
    Query(q): Query<SimulateQuery>,
) -> impl IntoResponse {
    match execute_simulation(&state, &q).await {
        Ok((result, _)) => {
            let theme = q.theme.as_deref().unwrap_or("dark");
            let svg = chart::render_x_card_svg(&result, theme);
            (
                StatusCode::OK,
                [(header::CONTENT_TYPE, "image/svg+xml; charset=utf-8")],
                svg,
            )
                .into_response()
        }
        Err((status, msg)) => err_json(status, msg).into_response(),
    }
}

pub fn init_tracing() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "centaur_curve=info,tower_http=info".into()),
        )
        .try_init();
}

pub fn build_app() -> (Router, &'static str) {
    let _ = dotenvy::dotenv();
    let _ = dotenvy::from_filename(".env.local");

    let base_url = env::var("CENTAUR_API_BASE_URL")
        .unwrap_or_else(|_| "https://api.centaur.io/v2".to_string());
    let api_key = env::var("CENTAUR_API_KEY").ok();

    let centaur = CentaurClient::new(base_url, api_key);
    let mode = if centaur.has_live_key() {
        "LIVE (Centaur REST v2)"
    } else {
        "PREVIEW (set CENTAUR_API_KEY in .env for live data)"
    };

    let state = AppState { centaur };

    let app = Router::new()
        .route("/", get(index_handler))
        .route("/api/health", get(health_handler))
        .route("/api/settings/api-key", post(update_api_key_handler))
        .route("/api/rankings", get(rankings_handler))
        .route("/api/traders/search", get(search_traders_handler))
        .route("/api/simulate", get(simulate_handler))
        .route("/api/card.svg", get(card_svg_handler))
        .route("/api/theses", get(theses_handler))
        .layer(
            CorsLayer::new()
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        )
        .layer(TraceLayer::new_for_http())
        .with_state(state);

    (app, mode)
}
