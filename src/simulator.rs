use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{DateTime, Duration, Utc};

use crate::models::{
    AssetClassFilter, AssetInfo, CentaurOpenPosition, CentaurPosition, DirectionFilter,
    EnrichedOpenPosition, EquityPoint, ExecutedTrade, LiveConfluenceAlert, PerformanceWindow,
    RankedTrader, SimulationConfig, SimulationResult, SimulationStats, TraderAttribution,
};

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

fn parse_utc(iso: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(iso)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn matches_asset_class(asset: Option<&AssetInfo>, filter: AssetClassFilter) -> bool {
    if filter == AssetClassFilter::All {
        return true;
    }
    let raw = asset
        .and_then(|a| a.resolved_asset_class.as_deref().or(a.asset_class.as_deref()))
        .unwrap_or("other")
        .to_lowercase();
    match filter {
        AssetClassFilter::All => true,
        AssetClassFilter::Crypto => raw == "crypto",
        AssetClassFilter::Equities => raw == "equities" || raw == "stocks" || raw == "indices",
        AssetClassFilter::Macro => raw == "commodities" || raw == "fx" || raw == "indices",
    }
}

fn direction_matches(dir: &str, filter: DirectionFilter) -> bool {
    match filter {
        DirectionFilter::All => true,
        DirectionFilter::Long => dir.eq_ignore_ascii_case("long"),
        DirectionFilter::Short => dir.eq_ignore_ascii_case("short"),
    }
}

struct EligiblePos<'a> {
    pos: &'a CentaurPosition,
    raw_return: f64,
    status: &'static str,
    open_dt: DateTime<Utc>,
}

struct CandidateSignal {
    id: String,
    asset_id: i64,
    direction: String,
    entry_date: String,
    exit_date: String,
    open_price: Option<f64>,
    raw_return_pct: f64,
    trader_ids: Vec<i64>,
    status: String,
}

#[derive(Default)]
struct AttrAcc {
    trades: usize,
    wins: usize,
    total_pnl_usd: f64,
    sum_return_pct: f64,
    best_return: f64,
    best_call: Option<String>,
}

pub fn run_equity_simulation(
    mode: &str,
    config: SimulationConfig,
    traders: Vec<RankedTrader>,
    positions: &[CentaurPosition],
    open_positions: &[CentaurOpenPosition],
    assets: &HashMap<i64, AssetInfo>,
    btc_closes: &BTreeMap<String, f64>,
) -> SimulationResult {
    let now = Utc::now();
    let today_str = now.format("%Y-%m-%d").to_string();

    let trader_names: HashMap<i64, String> = traders
        .iter()
        .map(|t| (t.trader_id, t.name.clone()))
        .collect();
    let trader_avatars: HashMap<i64, Option<String>> = traders
        .iter()
        .map(|t| (t.trader_id, t.avatar_url.clone()))
        .collect();

    // Index live open positions by (trader_id, asset_id, direction) for MTM fallback
    let mut open_map: HashMap<(i64, i64, String), &CentaurOpenPosition> = HashMap::new();
    for op in open_positions {
        open_map.insert((op.trader_id, op.asset_id, op.direction.to_lowercase()), op);
    }

    // 1. Filter positions & resolve horizon returns
    let mut eligible: Vec<EligiblePos<'_>> = Vec::new();
    for p in positions {
        if !direction_matches(&p.direction, config.direction) {
            continue;
        }
        if !matches_asset_class(assets.get(&p.asset_id), config.asset_class) {
            continue;
        }
        let Some(open_dt) = parse_utc(&p.open_at) else {
            continue;
        };

        let horizon_ret = p.time_based_performances.as_ref().and_then(|tbp| match config.horizon {
            PerformanceWindow::D1 => tbp.d1.as_ref().and_then(|x| x.return_percentage),
            PerformanceWindow::D7 => tbp.d7.as_ref().and_then(|x| x.return_percentage),
            PerformanceWindow::D30 => tbp.d30.as_ref().and_then(|x| x.return_percentage),
        });

        let (raw_return, status) = match horizon_ret {
            Some(r) if r.is_finite() => (r, "settled"),
            _ => {
                let key = (p.trader_id, p.asset_id, p.direction.to_lowercase());
                match open_map
                    .get(&key)
                    .and_then(|op| op.current_return_percentage)
                {
                    Some(r) if r.is_finite() => (r, "open_mtm"),
                    _ => continue,
                }
            }
        };

        eligible.push(EligiblePos {
            pos: p,
            raw_return,
            status,
            open_dt,
        });
    }

    eligible.sort_by_key(|e| e.open_dt);

    // 2. Apply confluence clustering if min_confluence > 1
    let mut signals: Vec<CandidateSignal> = Vec::new();
    let horizon_dur = Duration::days(config.horizon.days());
    let conf_dur = Duration::hours(config.confluence_window_hours.max(1));

    if config.min_confluence <= 1 {
        for item in &eligible {
            let exit_dt = if item.status == "open_mtm" {
                now
            } else {
                (item.open_dt + horizon_dur).min(now)
            };
            signals.push(CandidateSignal {
                id: format!("pos-{}", item.pos.id),
                asset_id: item.pos.asset_id,
                direction: item.pos.direction.to_lowercase(),
                entry_date: item.open_dt.format("%Y-%m-%d").to_string(),
                exit_date: exit_dt.format("%Y-%m-%d").to_string(),
                open_price: item.pos.open_price,
                raw_return_pct: item.raw_return,
                trader_ids: vec![item.pos.trader_id],
                status: item.status.to_string(),
            });
        }
    } else {
        let mut groups: HashMap<(i64, String), Vec<&EligiblePos<'_>>> = HashMap::new();
        for item in &eligible {
            groups
                .entry((item.pos.asset_id, item.pos.direction.to_lowercase()))
                .or_default()
                .push(item);
        }

        for ((asset_id, dir), list) in groups {
            let mut i = 0;
            while i < list.len() {
                let anchor = list[i];
                let mut cluster = vec![anchor];
                let mut seen = HashSet::new();
                seen.insert(anchor.pos.trader_id);
                let mut j = i + 1;

                while j < list.len() && (list[j].open_dt - anchor.open_dt) <= conf_dur {
                    if seen.insert(list[j].pos.trader_id) {
                        cluster.push(list[j]);
                    }
                    j += 1;
                }

                if seen.len() >= config.min_confluence {
                    let trigger = cluster[config.min_confluence - 1];
                    let avg_ret =
                        cluster.iter().map(|c| c.raw_return).sum::<f64>() / (cluster.len() as f64);
                    let any_settled = cluster.iter().any(|c| c.status == "settled");
                    let exit_date = if any_settled {
                        (trigger.open_dt + horizon_dur)
                            .min(now)
                            .format("%Y-%m-%d")
                            .to_string()
                    } else {
                        today_str.clone()
                    };

                    signals.push(CandidateSignal {
                        id: format!("conf-{asset_id}-{dir}-{}", trigger.pos.id),
                        asset_id,
                        direction: dir.clone(),
                        entry_date: trigger.open_dt.format("%Y-%m-%d").to_string(),
                        exit_date,
                        open_price: trigger.pos.open_price,
                        raw_return_pct: round2(avg_ret),
                        trader_ids: cluster.iter().map(|c| c.pos.trader_id).collect(),
                        status: if any_settled {
                            "settled".into()
                        } else {
                            "open_mtm".into()
                        },
                    });
                    i = j;
                } else {
                    i += 1;
                }
            }
        }
    }

    signals.sort_by(|a, b| a.exit_date.cmp(&b.exit_date));

    // 3. Simulate equity curve, trade ledger, and per-trader attribution
    let mut equity = config.initial_capital;
    let mut peak_equity = equity;
    let mut max_drawdown_pct = 0.0_f64;

    let mut executed_trades: Vec<ExecutedTrade> = Vec::with_capacity(signals.len());
    let mut daily_settlements: HashMap<String, (f64, usize)> = HashMap::new();
    let mut attr_map: HashMap<i64, AttrAcc> = HashMap::new();

    let mut gross_profit = 0.0_f64;
    let mut gross_loss = 0.0_f64;
    let mut wins: usize = 0;
    let mut sum_win_pct = 0.0_f64;
    let mut sum_loss_pct = 0.0_f64;
    let mut applied_returns: Vec<f64> = Vec::with_capacity(signals.len());

    for sig in signals {
        let mut applied_ret = sig.raw_return_pct;
        if let Some(sl) = config.stop_loss_pct {
            if sl > 0.0 && applied_ret < -sl {
                applied_ret = -sl;
            }
        }

        let base_cap = if config.compounding {
            equity
        } else {
            config.initial_capital
        };
        let allocated = base_cap * (config.position_size_pct / 100.0);
        let pnl_usd = allocated * (applied_ret / 100.0);
        equity = (equity + pnl_usd).max(0.0);

        if equity > peak_equity {
            peak_equity = equity;
        }
        if peak_equity > 0.0 {
            let dd = ((peak_equity - equity) / peak_equity) * 100.0;
            if dd > max_drawdown_pct {
                max_drawdown_pct = dd;
            }
        }

        if pnl_usd > 0.0 {
            gross_profit += pnl_usd;
            wins += 1;
            sum_win_pct += applied_ret;
        } else if pnl_usd < 0.0 {
            gross_loss += pnl_usd.abs();
            sum_loss_pct += applied_ret;
        }
        applied_returns.push(applied_ret);

        let asset = assets.get(&sig.asset_id);
        let symbol = asset
            .map(|a| a.symbol.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("ASSET-{}", sig.asset_id));
        let asset_name = asset
            .map(|a| a.name.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("Asset #{}", sig.asset_id));
        let asset_class = asset
            .and_then(|a| a.resolved_asset_class.clone().or_else(|| a.asset_class.clone()))
            .unwrap_or_else(|| "other".into());
        let asset_logo_url = asset.and_then(|a| a.logo_url.clone());

        // Per-trader attribution
        let share = 1.0 / (sig.trader_ids.len().max(1) as f64);
        for &tid in &sig.trader_ids {
            let entry = attr_map.entry(tid).or_insert_with(|| AttrAcc {
                best_return: f64::NEG_INFINITY,
                ..AttrAcc::default()
            });
            entry.trades += 1;
            if pnl_usd > 0.0 {
                entry.wins += 1;
            }
            entry.total_pnl_usd += pnl_usd * share;
            entry.sum_return_pct += applied_ret;
            if applied_ret > entry.best_return {
                entry.best_return = applied_ret;
                entry.best_call = Some(format!(
                    "{} {} ({}{:.1}%)",
                    symbol,
                    sig.direction.to_uppercase(),
                    if applied_ret > 0.0 { "+" } else { "" },
                    applied_ret
                ));
            }
        }

        let names: Vec<String> = sig
            .trader_ids
            .iter()
            .map(|id| {
                trader_names
                    .get(id)
                    .cloned()
                    .unwrap_or_else(|| format!("#{id}"))
            })
            .collect();
        let avatars: Vec<Option<String>> = sig
            .trader_ids
            .iter()
            .map(|id| trader_avatars.get(id).cloned().flatten())
            .collect();

        let entry_ref = daily_settlements.entry(sig.exit_date.clone()).or_insert((equity, 0));
        entry_ref.0 = equity;
        entry_ref.1 += 1;

        executed_trades.push(ExecutedTrade {
            id: sig.id,
            asset_id: sig.asset_id,
            asset_symbol: symbol,
            asset_name,
            asset_class,
            asset_logo_url,
            direction: sig.direction,
            entry_date: sig.entry_date,
            exit_date: sig.exit_date,
            open_price: sig.open_price,
            raw_return_pct: round2(sig.raw_return_pct),
            applied_return_pct: round2(applied_ret),
            pnl_usd: round2(pnl_usd),
            equity_after: round2(equity),
            confluence_count: sig.trader_ids.len(),
            trader_ids: sig.trader_ids,
            trader_names: names,
            trader_avatars: avatars,
            status: sig.status,
        });
    }

    // 4. Build continuous daily equity curve + BTC benchmark
    let mut curve: Vec<EquityPoint> = Vec::new();
    let start_date = executed_trades
        .iter()
        .map(|t| t.entry_date.clone())
        .min();
    let end_date = executed_trades
        .iter()
        .map(|t| t.exit_date.clone())
        .max()
        .or_else(|| start_date.clone());

    if let (Some(ref s_str), Some(ref e_str)) = (&start_date, &end_date) {
        if let (Ok(mut cur_date), Ok(end_naive)) = (
            chrono::NaiveDate::parse_from_str(s_str, "%Y-%m-%d"),
            chrono::NaiveDate::parse_from_str(e_str, "%Y-%m-%d"),
        ) {
            let get_btc_on_or_before = |day: &str| -> Option<f64> {
                btc_closes
                    .range(..=day.to_string())
                    .next_back()
                    .map(|(_, &p)| p)
                    .or_else(|| btc_closes.values().next().copied())
            };

            let start_btc = get_btc_on_or_before(s_str);
            let mut running_equity = config.initial_capital;
            let mut running_peak = config.initial_capital;

            while cur_date <= end_naive {
                let day = cur_date.format("%Y-%m-%d").to_string();
                let mut settled_today = 0;
                if let Some(&(eq, count)) = daily_settlements.get(&day) {
                    running_equity = eq;
                    settled_today = count;
                }
                if running_equity > running_peak {
                    running_peak = running_equity;
                }
                let dd_pct = if running_peak > 0.0 {
                    -((running_peak - running_equity) / running_peak) * 100.0
                } else {
                    0.0
                };

                let (btc_equity, btc_return_pct) = match (start_btc, get_btc_on_or_before(&day)) {
                    (Some(s_btc), Some(c_btc)) if s_btc > 0.0 => {
                        let b_eq = round2((c_btc / s_btc) * config.initial_capital);
                        let b_ret = round2(((b_eq - config.initial_capital) / config.initial_capital) * 100.0);
                        (Some(b_eq), Some(b_ret))
                    }
                    _ => (None, None),
                };

                curve.push(EquityPoint {
                    date: day,
                    strategy_equity: round2(running_equity),
                    strategy_return_pct: round2(
                        ((running_equity - config.initial_capital) / config.initial_capital) * 100.0,
                    ),
                    btc_equity,
                    btc_return_pct,
                    drawdown_pct: round2(dd_pct),
                    trades_settled: settled_today,
                });

                cur_date += Duration::days(1);
            }
        }
    }

    // 5. Enrich live open positions + compute Live Confluence Alerts
    let filtered_open: Vec<&CentaurOpenPosition> = open_positions
        .iter()
        .filter(|op| {
            direction_matches(&op.direction, config.direction)
                && matches_asset_class(assets.get(&op.asset_id), config.asset_class)
        })
        .collect();

    let mut open_groups: HashMap<(i64, String), Vec<&CentaurOpenPosition>> = HashMap::new();
    for op in &filtered_open {
        open_groups
            .entry((op.asset_id, op.direction.to_lowercase()))
            .or_default()
            .push(op);
    }

    let mut live_confluence: Vec<LiveConfluenceAlert> = Vec::new();
    for ((asset_id, dir), list) in &open_groups {
        let distinct_ids: Vec<i64> = list
            .iter()
            .map(|p| p.trader_id)
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        if distinct_ids.len() >= 2 {
            let asset = assets.get(asset_id);
            let rets: Vec<f64> = list
                .iter()
                .filter_map(|p| p.current_return_percentage)
                .filter(|r| r.is_finite())
                .collect();
            let avg_ret = if rets.is_empty() {
                None
            } else {
                Some(round2(rets.iter().sum::<f64>() / (rets.len() as f64)))
            };
            let latest_open_at = list
                .iter()
                .map(|p| p.open_at.clone())
                .max()
                .unwrap_or_default();

            live_confluence.push(LiveConfluenceAlert {
                asset_id: *asset_id,
                asset_symbol: asset
                    .map(|a| a.symbol.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("ASSET-{asset_id}")),
                asset_name: asset
                    .map(|a| a.name.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("Asset #{asset_id}")),
                asset_logo_url: asset.and_then(|a| a.logo_url.clone()),
                direction: dir.clone(),
                trader_count: distinct_ids.len(),
                trader_names: distinct_ids
                    .iter()
                    .map(|id| {
                        trader_names
                            .get(id)
                            .cloned()
                            .unwrap_or_else(|| format!("Trader #{id}"))
                    })
                    .collect(),
                avg_open_return_pct: avg_ret,
                latest_open_at,
            });
        }
    }
    live_confluence.sort_by(|a, b| b.trader_count.cmp(&a.trader_count));

    let mut enriched_open: Vec<EnrichedOpenPosition> = filtered_open
        .into_iter()
        .map(|op| {
            let asset = assets.get(&op.asset_id);
            let key = (op.asset_id, op.direction.to_lowercase());
            let conf_count = open_groups
                .get(&key)
                .map(|list| list.iter().map(|x| x.trader_id).collect::<HashSet<_>>().len())
                .unwrap_or(1);

            EnrichedOpenPosition {
                id: op.id,
                asset_id: op.asset_id,
                asset_symbol: asset
                    .map(|a| a.symbol.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("ASSET-{}", op.asset_id)),
                asset_name: asset
                    .map(|a| a.name.clone())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("Asset #{}", op.asset_id)),
                asset_class: asset
                    .and_then(|a| a.resolved_asset_class.clone().or_else(|| a.asset_class.clone()))
                    .unwrap_or_else(|| "other".into()),
                asset_logo_url: asset.and_then(|a| a.logo_url.clone()),
                direction: op.direction.to_lowercase(),
                trader_id: op.trader_id,
                trader_name: trader_names
                    .get(&op.trader_id)
                    .cloned()
                    .unwrap_or_else(|| format!("Trader #{}", op.trader_id)),
                trader_avatar_url: trader_avatars.get(&op.trader_id).cloned().flatten(),
                open_at: op.open_at.clone(),
                open_price: op.open_price,
                current_price: op.current_price,
                current_return_percentage: op.current_return_percentage.map(round2),
                quote_symbol: op.quote_symbol.clone(),
                confluence_count: conf_count,
            }
        })
        .collect();
    enriched_open.sort_by(|a, b| b.open_at.cmp(&a.open_at));

    // 6. Per-trader attribution
    let mut attribution: Vec<TraderAttribution> = traders
        .iter()
        .map(|t| {
            if let Some(a) = attr_map.get(&t.trader_id) {
                TraderAttribution {
                    trader_id: t.trader_id,
                    name: t.name.clone(),
                    avatar_url: t.avatar_url.clone(),
                    trades: a.trades,
                    wins: a.wins,
                    win_rate_pct: if a.trades > 0 {
                        round1((a.wins as f64 / a.trades as f64) * 100.0)
                    } else {
                        0.0
                    },
                    total_pnl_usd: round2(a.total_pnl_usd),
                    avg_return_pct: if a.trades > 0 {
                        round2(a.sum_return_pct / a.trades as f64)
                    } else {
                        0.0
                    },
                    best_call: a.best_call.clone(),
                }
            } else {
                TraderAttribution {
                    trader_id: t.trader_id,
                    name: t.name.clone(),
                    avatar_url: t.avatar_url.clone(),
                    trades: 0,
                    wins: 0,
                    win_rate_pct: 0.0,
                    total_pnl_usd: 0.0,
                    avg_return_pct: 0.0,
                    best_call: None,
                }
            }
        })
        .collect();
    attribution.sort_by(|a, b| {
        b.total_pnl_usd
            .partial_cmp(&a.total_pnl_usd)
            .unwrap_or(std::cmp::Ordering::Equal)
    });

    // 7. Summary stats
    let total_trades = executed_trades.len();
    let total_return_pct = round2(((equity - config.initial_capital) / config.initial_capital) * 100.0);
    let btc_return_pct = curve.last().and_then(|p| p.btc_return_pct);
    let alpha_vs_btc_pct = btc_return_pct.map(|b| round2(total_return_pct - b));

    let losses = total_trades.saturating_sub(wins);
    let avg_return_per_trade_pct = if total_trades > 0 {
        round2(applied_returns.iter().sum::<f64>() / total_trades as f64)
    } else {
        0.0
    };

    let sharpe_estimate = if applied_returns.len() >= 3 {
        let n = applied_returns.len() as f64;
        let mean = applied_returns.iter().sum::<f64>() / n;
        let var = applied_returns
            .iter()
            .map(|r| (r - mean).powi(2))
            .sum::<f64>()
            / (n - 1.0);
        let std = var.sqrt();
        if std > 0.0 {
            Some(round2((mean / std) * n.sqrt()))
        } else {
            None
        }
    } else {
        None
    };

    let settled_trades = executed_trades.iter().filter(|t| t.status == "settled").count();
    let open_mtm_trades = total_trades.saturating_sub(settled_trades);

    let stats = SimulationStats {
        final_equity: round2(equity),
        total_return_pct,
        btc_return_pct,
        alpha_vs_btc_pct,
        max_drawdown_pct: round2(max_drawdown_pct),
        win_rate_pct: if total_trades > 0 {
            round1((wins as f64 / total_trades as f64) * 100.0)
        } else {
            0.0
        },
        profit_factor: if gross_loss > 0.0 {
            Some(round2(gross_profit / gross_loss))
        } else if gross_profit > 0.0 {
            Some(99.9)
        } else {
            None
        },
        avg_return_per_trade_pct,
        avg_win_pct: if wins > 0 {
            round2(sum_win_pct / wins as f64)
        } else {
            0.0
        },
        avg_loss_pct: if losses > 0 {
            round2(sum_loss_pct / losses as f64)
        } else {
            0.0
        },
        sharpe_estimate,
        total_trades,
        settled_trades,
        open_mtm_trades,
        open_positions_count: enriched_open.len(),
        start_date,
        end_date,
    };

    executed_trades.reverse();

    SimulationResult {
        mode: mode.to_string(),
        config,
        traders,
        stats,
        curve,
        trades: executed_trades,
        open_positions: enriched_open,
        attribution,
        live_confluence,
        generated_at: now.to_rfc3339(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo::{
        preview_assets, preview_btc_closes, preview_open_positions, preview_positions,
        preview_traders,
    };

    #[test]
    fn simulates_preview_basket_and_confluence() {
        let ids = vec![101, 102, 103, 104, 105];
        let traders = preview_traders()
            .into_iter()
            .filter(|t| ids.contains(&t.trader_id))
            .collect();
        let positions = preview_positions(&ids);
        let open_positions = preview_open_positions(&ids);
        let assets = preview_assets();
        let btc = preview_btc_closes(95);

        let cfg = SimulationConfig {
            trader_ids: ids.clone(),
            direction: DirectionFilter::All,
            asset_class: AssetClassFilter::All,
            horizon: PerformanceWindow::D30,
            initial_capital: 10_000.0,
            position_size_pct: 15.0,
            compounding: true,
            stop_loss_pct: Some(15.0),
            min_confluence: 1,
            confluence_window_hours: 48,
        };

        let res = run_equity_simulation("preview", cfg, traders, &positions, &open_positions, &assets, &btc);
        assert!(res.stats.total_trades > 0);
        assert!(!res.curve.is_empty());
        assert!(!res.attribution.is_empty());
        assert!(!res.live_confluence.is_empty());
    }
}
