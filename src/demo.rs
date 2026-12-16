use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Duration, Utc};

use crate::models::{
    AssetInfo, AssetThesis, CentaurOpenPosition, CentaurPosition, PositionTimeBasedPerformances,
    PositionWindowPerf, RankedTrader,
};

pub fn preview_traders() -> Vec<RankedTrader> {
    vec![
        RankedTrader {
            trader_id: 101,
            rank: 1,
            name: "Mert".into(),
            slug: Some("mert".into()),
            avatar_url: None,
            platform: Some("x".into()),
            handle: Some("@0xMert_".into()),
            metric_value: Some(2.84),
            position_count: 24,
            event_count: 58,
            win_rate_percentage: Some(70.8),
            average_return_percentage: Some(18.4),
            median_return_percentage: Some(11.2),
            sharpe_ratio: Some(2.84),
            scored_positions_count: 22,
        },
        RankedTrader {
            trader_id: 102,
            rank: 2,
            name: "Icebergy".into(),
            slug: Some("icebergy".into()),
            avatar_url: None,
            platform: Some("x".into()),
            handle: Some("@icebergy_".into()),
            metric_value: Some(2.51),
            position_count: 31,
            event_count: 74,
            win_rate_percentage: Some(67.7),
            average_return_percentage: Some(15.9),
            median_return_percentage: Some(9.8),
            sharpe_ratio: Some(2.51),
            scored_positions_count: 29,
        },
        RankedTrader {
            trader_id: 103,
            rank: 3,
            name: "Awawat".into(),
            slug: Some("awawat".into()),
            avatar_url: None,
            platform: Some("x".into()),
            handle: Some("@Awawat_Trades".into()),
            metric_value: Some(2.26),
            position_count: 19,
            event_count: 41,
            win_rate_percentage: Some(63.2),
            average_return_percentage: Some(14.1),
            median_return_percentage: Some(8.5),
            sharpe_ratio: Some(2.26),
            scored_positions_count: 18,
        },
        RankedTrader {
            trader_id: 104,
            rank: 4,
            name: "Taiki Maeda".into(),
            slug: Some("taiki-maeda".into()),
            avatar_url: None,
            platform: Some("x".into()),
            handle: Some("@TaikiMaeda2".into()),
            metric_value: Some(1.98),
            position_count: 27,
            event_count: 62,
            win_rate_percentage: Some(62.9),
            average_return_percentage: Some(11.6),
            median_return_percentage: Some(7.4),
            sharpe_ratio: Some(1.98),
            scored_positions_count: 25,
        },
        RankedTrader {
            trader_id: 105,
            rank: 5,
            name: "Peter Brandt".into(),
            slug: Some("peter-brandt".into()),
            avatar_url: None,
            platform: Some("x".into()),
            handle: Some("@PeterLBrandt".into()),
            metric_value: Some(1.87),
            position_count: 22,
            event_count: 49,
            win_rate_percentage: Some(59.1),
            average_return_percentage: Some(12.8),
            median_return_percentage: Some(6.9),
            sharpe_ratio: Some(1.87),
            scored_positions_count: 20,
        },
        RankedTrader {
            trader_id: 106,
            rank: 6,
            name: "Citrini".into(),
            slug: Some("citrini".into()),
            avatar_url: None,
            platform: Some("x".into()),
            handle: Some("@Citrini7".into()),
            metric_value: Some(1.79),
            position_count: 18,
            event_count: 39,
            win_rate_percentage: Some(66.7),
            average_return_percentage: Some(13.4),
            median_return_percentage: Some(9.1),
            sharpe_ratio: Some(1.79),
            scored_positions_count: 17,
        },
        RankedTrader {
            trader_id: 107,
            rank: 7,
            name: "Ansem".into(),
            slug: Some("ansem".into()),
            avatar_url: None,
            platform: Some("x".into()),
            handle: Some("@blknoiz06".into()),
            metric_value: Some(1.54),
            position_count: 42,
            event_count: 115,
            win_rate_percentage: Some(54.8),
            average_return_percentage: Some(16.2),
            median_return_percentage: Some(5.4),
            sharpe_ratio: Some(1.54),
            scored_positions_count: 39,
        },
        RankedTrader {
            trader_id: 108,
            rank: 8,
            name: "Serenity".into(),
            slug: Some("serenity".into()),
            avatar_url: None,
            platform: Some("x".into()),
            handle: Some("@SerenityMacro".into()),
            metric_value: Some(1.49),
            position_count: 16,
            event_count: 33,
            win_rate_percentage: Some(62.5),
            average_return_percentage: Some(9.7),
            median_return_percentage: Some(6.1),
            sharpe_ratio: Some(1.49),
            scored_positions_count: 15,
        },
    ]
}

pub fn preview_assets() -> HashMap<i64, AssetInfo> {
    let list = vec![
        (1, "Bitcoin", "BTC", "crypto"),
        (2, "Solana", "SOL", "crypto"),
        (3, "Zcash", "ZEC", "crypto"),
        (4, "Hyperliquid", "HYPE", "crypto"),
        (5, "NVIDIA", "NVDA", "equities"),
        (6, "Gold", "XAU", "commodities"),
        (7, "Ethereum", "ETH", "crypto"),
        (8, "S&P 500", "SPX", "indices"),
    ];
    list.into_iter()
        .map(|(id, name, sym, cls)| {
            (
                id,
                AssetInfo {
                    id,
                    name: name.into(),
                    symbol: sym.into(),
                    slug: Some(sym.to_lowercase()),
                    logo_url: None,
                    asset_class: Some(cls.into()),
                    resolved_asset_class: Some(cls.into()),
                },
            )
        })
        .collect()
}

fn days_ago_iso(days: i64) -> String {
    (Utc::now() - Duration::days(days)).to_rfc3339()
}

pub fn preview_positions(trader_ids: &[i64]) -> Vec<CentaurPosition> {
    let selected: HashSet<i64> = trader_ids.iter().copied().collect();
    let templates: &[(i64, i64, &str, i64, f64, f64, f64, f64)] = &[
        (101, 2, "long", 82, 148.0, 3.2, 11.4, 28.5),
        (102, 2, "long", 81, 151.0, 2.8, 10.1, 25.9),
        (103, 1, "long", 76, 84200.0, 1.5, 6.2, 14.8),
        (105, 6, "long", 74, 2640.0, 0.8, 3.4, 9.2),
        (104, 7, "short", 70, 3420.0, -2.1, 5.8, 11.4),
        (101, 4, "long", 66, 18.4, 6.1, 19.2, 41.0),
        (102, 4, "long", 65, 19.1, 4.5, 16.8, 36.2),
        (107, 4, "long", 65, 19.3, 3.9, 15.2, 34.4),
        (106, 5, "long", 60, 132.0, 1.9, 7.4, 18.6),
        (108, 8, "short", 56, 6020.0, -1.4, -4.8, -9.5),
        (103, 7, "long", 52, 3180.0, -3.4, -8.6, -14.2),
        (102, 3, "long", 49, 242.0, 5.2, 18.5, 38.4),
        (101, 3, "long", 48, 249.0, 4.1, 16.0, 33.1),
        (105, 1, "long", 44, 89500.0, 2.1, 5.5, 12.6),
        (104, 2, "short", 41, 215.0, -4.2, -11.3, -18.7),
        (106, 6, "long", 38, 2710.0, 1.1, 4.2, 8.9),
        (103, 4, "long", 34, 24.8, 3.4, 12.1, 22.8),
        (101, 1, "long", 31, 92100.0, 1.8, 4.9, 10.4),
        (102, 1, "long", 30, 92800.0, 1.4, 4.1, 9.6),
        (107, 2, "long", 26, 196.0, -2.8, -6.4, 15.3),
        (104, 5, "long", 21, 141.0, 2.2, 8.1, 14.2),
        (105, 6, "short", 18, 2890.0, 1.5, 3.9, 6.4),
        (108, 1, "long", 14, 96400.0, 0.9, 3.7, 7.2),
        (101, 4, "long", 10, 28.9, 4.2, 11.6, 16.5),
        (102, 4, "long", 9, 29.5, 3.1, 9.8, 14.1),
        (103, 5, "long", 6, 148.0, 1.7, 5.4, 8.9),
    ];

    templates
        .iter()
        .enumerate()
        .filter(|(_, t)| selected.contains(&t.0))
        .map(|(idx, t)| CentaurPosition {
            id: 9000 + idx as i64,
            trader_id: t.0,
            asset_id: t.1,
            direction: t.2.to_string(),
            open_at: days_ago_iso(t.3),
            open_price: Some(t.4),
            quote_symbol: Some("USD".into()),
            time_based_performances: Some(PositionTimeBasedPerformances {
                d1: Some(PositionWindowPerf {
                    return_percentage: Some(t.5),
                }),
                d7: Some(PositionWindowPerf {
                    return_percentage: Some(t.6),
                }),
                d30: if t.3 >= 30 {
                    Some(PositionWindowPerf {
                        return_percentage: Some(t.7),
                    })
                } else {
                    None
                },
            }),
        })
        .collect()
}

pub fn preview_open_positions(trader_ids: &[i64]) -> Vec<CentaurOpenPosition> {
    let selected: HashSet<i64> = trader_ids.iter().copied().collect();
    let rows: &[(i64, i64, i64, &str, i64, f64, f64, f64)] = &[
        (9501, 101, 4, "long", 10, 28.9, 33.4, 15.57),
        (9502, 102, 4, "long", 9, 29.5, 33.4, 13.22),
        (9503, 103, 5, "long", 6, 148.0, 156.2, 5.54),
        (9504, 104, 1, "long", 4, 98200.0, 101450.0, 3.31),
        (9505, 105, 6, "long", 3, 2795.0, 2840.0, 1.61),
        (9506, 106, 5, "long", 5, 149.2, 156.2, 4.69),
        (9507, 107, 2, "long", 2, 221.0, 214.8, -2.81),
        (9508, 108, 8, "short", 3, 6080.0, 6035.0, 0.74),
    ];

    rows.iter()
        .filter(|r| selected.contains(&r.1))
        .map(|r| CentaurOpenPosition {
            id: r.0,
            trader_id: r.1,
            asset_id: r.2,
            direction: r.3.to_string(),
            open_at: days_ago_iso(r.4),
            open_price: Some(r.5),
            current_price: Some(r.6),
            current_return_percentage: Some(r.7),
            quote_symbol: Some("USD".into()),
        })
        .collect()
}

pub fn preview_btc_closes(days: i64) -> BTreeMap<String, f64> {
    let mut map = BTreeMap::new();
    for i in (0..=days).rev() {
        let day = (Utc::now() - Duration::days(i))
            .format("%Y-%m-%d")
            .to_string();
        let wave = ((i as f64) * 0.27).sin() * 1400.0 + ((i as f64) * 0.13).cos() * 900.0;
        let price = (82000.0 + ((days - i) as f64) * 205.0 + wave).max(70000.0);
        map.insert(day, (price * 100.0).round() / 100.0);
    }
    map
}

pub fn preview_theses(asset_id: i64) -> Vec<AssetThesis> {
    let assets = preview_assets();
    let sym = assets
        .get(&asset_id)
        .map(|a| a.symbol.clone())
        .unwrap_or_else(|| format!("ASSET-{asset_id}"));

    vec![
        AssetThesis {
            id: serde_json::json!(format!("preview-bull-{asset_id}")),
            title: format!("{sym} Momentum & Fee-Flow Expansion"),
            statement: format!(
                "Top-ranked traders are adding to {sym} longs on pullbacks, citing accelerating volume share and resilient relative strength against peers."
            ),
            side: "bullish".into(),
            category: Some("fundamental".into()),
            horizon: Some("30D".into()),
            must_be_true: Some(format!(
                "{sym} holds higher-timeframe breakout structure while spot demand outpaces perp funding spikes."
            )),
            wrong_if: Some(format!(
                "Weekly close back below prior range high with declining volume and rising short interest."
            )),
            backer_count: 14,
            importance: Some(0.88),
        },
        AssetThesis {
            id: serde_json::json!(format!("preview-bear-{asset_id}")),
            title: format!("Crowded Positioning Risk on {sym}"),
            statement: format!(
                "Contrarian desks warn that late social longs in {sym} are vulnerable to a liquidity sweep if macro volatility expands."
            ),
            side: "bearish".into(),
            category: Some("positioning".into()),
            horizon: Some("7D".into()),
            must_be_true: Some(
                "Funding rates remain elevated while open interest climbs faster than spot inflows."
                    .into(),
            ),
            wrong_if: Some(
                "Clean spot-led squeeze clears overhead stops without leverage overheating.".into(),
            ),
            backer_count: 5,
            importance: Some(0.61),
        },
    ]
}
