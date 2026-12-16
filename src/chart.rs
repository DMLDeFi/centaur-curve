use std::fmt::Write;

use crate::models::{EquityPoint, SimulationResult};

fn fmt_usd(n: f64) -> String {
    let abs = n.abs().round() as i64;
    let s = abs.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if n < 0.0 {
        format!("-${formatted}")
    } else {
        format!("${formatted}")
    }
}

fn fmt_signed_pct(n: f64) -> String {
    if n > 0.0 {
        format!("+{n:.2}%")
    } else {
        format!("{n:.2}%")
    }
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Pure Rust SVG renderer for the interactive Equity Curve + Underwater Drawdown chart.
/// Returned inline with /api/simulate so zero client-side chart libraries are needed.
pub fn render_equity_svg(
    curve: &[EquityPoint],
    initial_capital: f64,
    show_btc: bool,
) -> String {
    if curve.is_empty() {
        return r##"<svg viewBox="0 0 920 340" xmlns="http://www.w3.org/2000/svg" class="cc-svg">
  <rect class="cc-empty-bg" width="920" height="340" fill="#0B0E11" rx="8"/>
  <text class="cc-empty-title" x="460" y="160" text-anchor="middle" fill="#EAECEF" font-size="14" font-weight="600" font-family="ui-monospace, monospace">NO SIMULATED TRADES MATCH CURRENT RULES</text>
  <text class="cc-empty-sub" x="460" y="186" text-anchor="middle" fill="#929AA5" font-size="12" font-family="system-ui, sans-serif">Select more traders, lower confluence, or switch direction to ALL</text>
</svg>"##
            .to_string();
    }

    let w = 920.0_f64;
    let main_h = 278.0_f64;
    let dd_top_y = 296.0_f64;
    let dd_h = 58.0_f64;
    let total_h = dd_top_y + dd_h + 14.0;
    let pad_l = 68.0_f64;
    let pad_r = 18.0_f64;
    let pad_t = 18.0_f64;
    let pad_b = 26.0_f64;
    let plot_w = w - pad_l - pad_r;
    let plot_h = main_h - pad_t - pad_b;

    let mut min_v = initial_capital;
    let mut max_v = initial_capital;
    for p in curve {
        if p.strategy_equity < min_v {
            min_v = p.strategy_equity;
        }
        if p.strategy_equity > max_v {
            max_v = p.strategy_equity;
        }
        if show_btc {
            if let Some(b) = p.btc_equity {
                if b < min_v {
                    min_v = b;
                }
                if b > max_v {
                    max_v = b;
                }
            }
        }
    }

    let span = (max_v - min_v).max(initial_capital * 0.05);
    let min_y = min_v - span * 0.10;
    let max_y = max_v + span * 0.12;

    let n = curve.len();
    let x_at = |i: usize| -> f64 {
        if n <= 1 {
            pad_l + plot_w / 2.0
        } else {
            pad_l + (i as f64 / (n - 1) as f64) * plot_w
        }
    };
    let y_at = |v: f64| -> f64 { pad_t + plot_h - ((v - min_y) / (max_y - min_y)) * plot_h };

    let is_pos = curve
        .last()
        .map(|p| p.strategy_equity >= initial_capital)
        .unwrap_or(true);
    let stroke = if is_pos { "#0ECB81" } else { "#F6465D" };

    let mut strat_line = String::new();
    let mut btc_line = String::new();
    let mut btc_started = false;
    let mut dots = String::new();

    for (i, p) in curve.iter().enumerate() {
        let x = x_at(i);
        let y = y_at(p.strategy_equity);
        let _ = write!(
            strat_line,
            "{}{:.1},{:.1} ",
            if i == 0 { "M" } else { "L" },
            x,
            y
        );
        if p.trades_settled > 0 {
            let _ = write!(
                dots,
                r##"<circle cx="{x:.1}" cy="{y:.1}" r="2.6" fill="{stroke}" fill-opacity="0.85"/>"##
            );
        }
        if show_btc {
            if let Some(b) = p.btc_equity {
                let by = y_at(b);
                let _ = write!(
                    btc_line,
                    "{}{:.1},{:.1} ",
                    if !btc_started { "M" } else { "L" },
                    x,
                    by
                );
                btc_started = true;
            }
        }
    }

    let last_x = x_at(n - 1);
    let first_x = x_at(0);
    let bottom_y = pad_t + plot_h;
    let strat_area = format!("{strat_line}L{last_x:.1},{bottom_y:.1} L{first_x:.1},{bottom_y:.1} Z");

    // Y gridlines
    let mut grid = String::new();
    for step in 0..=4 {
        let frac = step as f64 / 4.0;
        let val = min_y + frac * (max_y - min_y);
        let y = y_at(val);
        let label = fmt_usd(val);
        let _ = write!(
            grid,
            r##"<line class="cc-grid" x1="{pad_l:.1}" x2="{:.1}" y1="{y:.1}" y2="{y:.1}" stroke="#2B3139" stroke-width="1"/>
<text class="cc-axis" x="{:.1}" y="{:.1}" text-anchor="end" fill="#929AA5" font-size="11" font-family="ui-monospace, monospace">{label}</text>"##,
            w - pad_r,
            pad_l - 10.0,
            y + 3.5
        );
    }

    // X labels
    let mut x_labels = String::new();
    let mut indices = vec![0usize];
    if n > 2 {
        indices.push(n / 2);
    }
    if n > 1 {
        indices.push(n - 1);
    }
    for (pos, idx) in indices.iter().enumerate() {
        let anchor = if pos == 0 {
            "start"
        } else if pos == indices.len() - 1 {
            "end"
        } else {
            "middle"
        };
        let _ = write!(
            x_labels,
            r##"<text class="cc-axis" x="{:.1}" y="{:.1}" text-anchor="{anchor}" fill="#929AA5" font-size="11" font-family="ui-monospace, monospace">{}</text>"##,
            x_at(*idx),
            main_h - 6.0,
            curve[*idx].date
        );
    }

    // Underwater Drawdown
    let max_dd = curve
        .iter()
        .map(|p| p.drawdown_pct.abs())
        .fold(5.0_f64, f64::max);
    let mut dd_line = String::new();
    let mut dd_area = format!("M{first_x:.1},{dd_top_y:.1} ");
    for (i, p) in curve.iter().enumerate() {
        let x = x_at(i);
        let y = dd_top_y + (p.drawdown_pct.abs() / max_dd) * dd_h;
        let _ = write!(
            dd_line,
            "{}{:.1},{:.1} ",
            if i == 0 { "M" } else { "L" },
            x,
            y
        );
        let _ = write!(dd_area, "L{x:.1},{y:.1} ");
    }
    let _ = write!(dd_area, "L{last_x:.1},{dd_top_y:.1} Z");

    let base_y = y_at(initial_capital);
    let btc_path_el = if btc_started {
        format!(
            r##"<path class="cc-btc" d="{btc_line}" fill="none" stroke="#929AA5" stroke-width="1.6" stroke-dasharray="5 4" opacity="0.85"/>"##
        )
    } else {
        String::new()
    };

    format!(
        r##"<svg id="cc-equity-svg" viewBox="0 0 {w} {total_h:.0}" xmlns="http://www.w3.org/2000/svg" class="cc-svg" data-pad-l="{pad_l}" data-pad-r="{pad_r}" data-pad-t="{pad_t}" data-plot-h="{plot_h}" data-min-y="{min_y:.4}" data-max-y="{max_y:.4}" data-stroke="{stroke}">
  <defs>
    <linearGradient id="ccEqGrad" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="{stroke}" stop-opacity="0.24"/>
      <stop offset="100%" stop-color="{stroke}" stop-opacity="0.0"/>
    </linearGradient>
    <linearGradient id="ccDdGrad" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#F6465D" stop-opacity="0.06"/>
      <stop offset="100%" stop-color="#F6465D" stop-opacity="0.28"/>
    </linearGradient>
  </defs>
  {grid}
  <line class="cc-base" x1="{pad_l:.1}" x2="{:.1}" y1="{base_y:.1}" y2="{base_y:.1}" stroke="#3C4450" stroke-dasharray="3 4" stroke-width="1"/>
  <path d="{strat_area}" fill="url(#ccEqGrad)"/>
  {btc_path_el}
  <path d="{strat_line}" fill="none" stroke="{stroke}" stroke-width="2.4" stroke-linejoin="round" stroke-linecap="round"/>
  {dots}
  {x_labels}
  <line class="cc-dd-sep" x1="{pad_l:.1}" x2="{:.1}" y1="{dd_top_y:.1}" y2="{dd_top_y:.1}" stroke="#2B3139" stroke-width="1"/>
  <path d="{dd_area}" fill="url(#ccDdGrad)"/>
  <path d="{dd_line}" fill="none" stroke="#F6465D" stroke-width="1.4"/>
  <text class="cc-dd-label" x="{:.1}" y="{:.1}" text-anchor="end" fill="#929AA5" font-size="10.5" font-family="ui-monospace, monospace">DD 0%</text>
  <text x="{:.1}" y="{:.1}" text-anchor="end" fill="#F6465D" font-size="10.5" font-family="ui-monospace, monospace">-{max_dd:.0}%</text>
  <g id="cc-crosshair" opacity="0">
    <line id="cc-ch-line" class="cc-ch-line" x1="0" x2="0" y1="{pad_t}" y2="{:.1}" stroke="#FCD535" stroke-opacity="0.65" stroke-width="1" stroke-dasharray="3 3"/>
    <circle id="cc-ch-dot" class="cc-ch-dot" cx="0" cy="0" r="5" fill="{stroke}" stroke="#0B0E11" stroke-width="2"/>
  </g>
</svg>"##,
        w - pad_r,
        w - pad_r,
        pad_l - 10.0,
        dd_top_y + 4.0,
        pad_l - 10.0,
        dd_top_y + dd_h,
        dd_top_y + dd_h,
    )
}

/// Pure Rust 1200x675 poster-grade X-Card SVG generator served at GET /api/card.svg.
/// Zero external JS/CDN dependencies — converts cleanly to PNG on client canvas or downloads as SVG.
pub fn render_x_card_svg(sim: &SimulationResult, theme: &str) -> String {
    let is_light = theme.eq_ignore_ascii_case("light");
    let s = &sim.stats;
    let is_pos = s.total_return_pct >= 0.0;
    let up_color = if is_light { "#028A5B" } else { "#0ECB81" };
    let down_color = if is_light { "#CF304A" } else { "#F6465D" };
    let accent = if is_pos { up_color } else { down_color };
    let alpha_color = match s.alpha_vs_btc_pct {
        Some(a) if a >= 0.0 => up_color,
        Some(_) => down_color,
        None => if is_light { "#5E6673" } else { "#929AA5" },
    };

    let bg_outer = if is_light { "#FAFAFA" } else { "#0B0E11" };
    let bg_card = if is_light { "#FFFFFF" } else { "#1E2329" };
    let bg_tile = if is_light { "#F4F5F7" } else { "#0B0E11" };
    let stroke_border = if is_light { "#E4E7EC" } else { "#2B3139" };
    let ink_title = if is_light { "#181A20" } else { "#FFFFFF" };
    let ink_sub = if is_light { "#474D57" } else { "#EAECEF" };
    let ink_muted = if is_light { "#5E6673" } else { "#929AA5" };
    let ink_kpi_sub = if is_light { "#474D57" } else { "#B7BDC6" };
    let brand_bar_text = if is_light { "#B78300" } else { "#FCD535" };
    let brand_word = if is_light { "#181A20" } else { "#FFFFFF" };

    let ret_str = fmt_signed_pct(s.total_return_pct);
    let eq_str = fmt_usd(s.final_equity);
    let alpha_str = s
        .alpha_vs_btc_pct
        .map(fmt_signed_pct)
        .unwrap_or_else(|| "N/A".into());
    let dd_str = format!("-{:.2}%", s.max_drawdown_pct);
    let wr_str = format!("{:.1}%", s.win_rate_pct);

    let trader_summary = {
        let names: Vec<String> = sim.traders.iter().take(4).map(|t| t.name.clone()).collect();
        let extra = sim.traders.len().saturating_sub(4);
        if extra > 0 {
            format!("{} +{} more", names.join(" · "), extra)
        } else {
            names.join(" · ")
        }
    };

    let rule_line = format!(
        "{} TRADERS  |  {}  |  {} EXIT  |  {:.0}% SIZE{}",
        sim.traders.len(),
        format!("{:?}", sim.config.direction).to_uppercase(),
        sim.config.horizon.as_api_str(),
        sim.config.position_size_pct,
        if sim.config.min_confluence > 1 {
            format!("  |  >={} CONFLUENCE", sim.config.min_confluence)
        } else {
            String::new()
        }
    );

    // Build mini equity polyline for the 1200x675 card (x: 56..1144, y: 270..560)
    let cx0 = 56.0_f64;
    let cx1 = 1144.0_f64;
    let cy0 = 280.0_f64;
    let cy1 = 565.0_f64;
    let cw = cx1 - cx0;
    let ch = cy1 - cy0;

    let mut path_s = String::new();
    let mut path_b = String::new();
    let mut area_s = String::new();

    if !sim.curve.is_empty() {
        let init = sim.config.initial_capital;
        let mut min_v = init;
        let mut max_v = init;
        for p in &sim.curve {
            min_v = min_v.min(p.strategy_equity);
            max_v = max_v.max(p.strategy_equity);
            if let Some(b) = p.btc_equity {
                min_v = min_v.min(b);
                max_v = max_v.max(b);
            }
        }
        let span = (max_v - min_v).max(init * 0.05);
        let min_y = min_v - span * 0.08;
        let max_y = max_v + span * 0.10;
        let n = sim.curve.len();

        let mut b_started = false;
        for (i, p) in sim.curve.iter().enumerate() {
            let x = if n <= 1 {
                cx0 + cw / 2.0
            } else {
                cx0 + (i as f64 / (n - 1) as f64) * cw
            };
            let y = cy0 + ch - ((p.strategy_equity - min_y) / (max_y - min_y)) * ch;
            let _ = write!(path_s, "{}{:.1},{:.1} ", if i == 0 { "M" } else { "L" }, x, y);
            if let Some(b) = p.btc_equity {
                let by = cy0 + ch - ((b - min_y) / (max_y - min_y)) * ch;
                let _ = write!(path_b, "{}{:.1},{:.1} ", if !b_started { "M" } else { "L" }, x, by);
                b_started = true;
            }
        }
        area_s = format!("{path_s}L{cx1:.1},{cy1:.1} L{cx0:.1},{cy1:.1} Z");
    }

    format!(
        r##"<svg width="1200" height="675" viewBox="0 0 1200 675" xmlns="http://www.w3.org/2000/svg">
  <defs>
    <linearGradient id="cardArea" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="{accent}" stop-opacity="0.26"/>
      <stop offset="100%" stop-color="{accent}" stop-opacity="0.0"/>
    </linearGradient>
  </defs>
  <rect width="1200" height="675" fill="{bg_outer}"/>
  <rect x="24" y="24" width="1152" height="627" rx="12" fill="{bg_card}" stroke="{stroke_border}" stroke-width="1.5"/>

  <!-- Brand Header -->
  <rect x="56" y="54" width="10" height="32" rx="3" fill="#FCD535"/>
  <text x="80" y="79" fill="{brand_word}" font-size="28" font-weight="700" font-family="system-ui, sans-serif"><tspan fill="{brand_bar_text}">Centaur</tspan>Curve</text>
  <text x="1144" y="76" text-anchor="end" fill="{ink_muted}" font-size="13" font-family="ui-monospace, monospace">{rule_line}</text>
  <text x="56" y="110" fill="{ink_sub}" font-size="15" font-family="system-ui, sans-serif">{}</text>

  <!-- 4 KPI Cards -->
  <rect x="56" y="136" width="256" height="106" rx="8" fill="{bg_tile}" stroke="{stroke_border}"/>
  <text x="76" y="164" fill="{ink_muted}" font-size="12" font-family="ui-monospace, monospace">TOTAL RETURN</text>
  <text x="76" y="206" fill="{accent}" font-size="34" font-weight="700" font-family="ui-monospace, monospace">{ret_str}</text>
  <text x="76" y="228" fill="{ink_kpi_sub}" font-size="13" font-family="ui-monospace, monospace">Final Equity {eq_str}</text>

  <rect x="332" y="136" width="256" height="106" rx="8" fill="{bg_tile}" stroke="{stroke_border}"/>
  <text x="352" y="164" fill="{ink_muted}" font-size="12" font-family="ui-monospace, monospace">ALPHA VS BTC</text>
  <text x="352" y="206" fill="{alpha_color}" font-size="34" font-weight="700" font-family="ui-monospace, monospace">{alpha_str}</text>
  <text x="352" y="228" fill="{ink_kpi_sub}" font-size="13" font-family="ui-monospace, monospace">vs. BTC Buy &amp; Hold</text>

  <rect x="608" y="136" width="256" height="106" rx="8" fill="{bg_tile}" stroke="{stroke_border}"/>
  <text x="628" y="164" fill="{ink_muted}" font-size="12" font-family="ui-monospace, monospace">MAX DRAWDOWN</text>
  <text x="628" y="206" fill="{down_color}" font-size="34" font-weight="700" font-family="ui-monospace, monospace">{dd_str}</text>
  <text x="628" y="228" fill="{ink_kpi_sub}" font-size="13" font-family="ui-monospace, monospace">Peak-to-trough</text>

  <rect x="884" y="136" width="260" height="106" rx="8" fill="{bg_tile}" stroke="{stroke_border}"/>
  <text x="904" y="164" fill="{ink_muted}" font-size="12" font-family="ui-monospace, monospace">WIN RATE</text>
  <text x="904" y="206" fill="{ink_title}" font-size="34" font-weight="700" font-family="ui-monospace, monospace">{wr_str}</text>
  <text x="904" y="228" fill="{ink_kpi_sub}" font-size="13" font-family="ui-monospace, monospace">{} simulated signals</text>

  <!-- Chart Panel -->
  <rect x="56" y="264" width="1088" height="318" rx="8" fill="{bg_tile}" stroke="{stroke_border}"/>
  <path d="{area_s}" fill="url(#cardArea)"/>
  <path d="{path_b}" fill="none" stroke="{ink_muted}" stroke-width="2" stroke-dasharray="7 6"/>
  <path d="{path_s}" fill="none" stroke="{accent}" stroke-width="3.5" stroke-linejoin="round" stroke-linecap="round"/>

  <!-- Footer -->
  <text x="56" y="622" fill="{ink_muted}" font-size="13" font-family="ui-monospace, monospace">SMART MONEY EQUITY CURVE SIMULATOR  ·  BUILT IN RUST</text>
  <text x="1144" y="622" text-anchor="end" fill="{brand_bar_text}" font-size="13" font-weight="700" font-family="ui-monospace, monospace">POWERED BY CENTAUR REST V2 (@centaur_io)</text>
</svg>"##,
        xml_escape(&trader_summary),
        s.total_trades,
    )
}
