# CentaurCurve — Smart Money Equity Curve Simulator (100% Rust)

A single-binary **Rust** (`axum` + `tokio` + `reqwest`) strategy research & equity-curve simulator built on **Centaur's REST v2 API**.

Select any 1–N traders from Centaur's verified rankings (or search Centaur's full trader directory), apply execution rules (direction, asset class, holding horizon, sizing, stop-loss cap, and multi-trader confluence), reconstruct the historical equity curve vs. BTC Buy & Hold, audit per-trader PnL attribution, inspect live basket confluence + Centaur Asset Theses, and export a shareable PNG card for X.

Built for the **Centaur Builder Challenge**.

---

## 10-Minute Quick Start

### Prerequisites
- Rust toolchain (`rustc` / `cargo` 1.78+) — install via [rustup.rs](https://rustup.rs)
- A Centaur API key from [app.centaur.io](https://app.centaur.io) (**User Settings → API Keys**)

### Run Locally
```bash
# 1. Configure your Centaur API key
cp .env.example .env
# Edit .env and set CENTAUR_API_KEY=<your_key>

# 2. Run unit tests
cargo test

# 3. Build & start the server
cargo run --release
```

Open [http://localhost:3000](http://localhost:3000).

> Without `CENTAUR_API_KEY` set, CentaurCurve boots in **Preview Mode** with sample data so any reviewer can inspect the interface immediately. Adding `CENTAUR_API_KEY` switches all routes to 100% live Centaur REST v2 data with zero code changes.

---

## Centaur REST v2 Endpoints Used

All Centaur requests are executed server-side in `src/centaur.rs` using `x-api-key` authentication against `https://api.centaur.io/v2` with an in-memory TTL cache:

| Centaur Endpoint | Purpose in CentaurCurve |
| :--- | :--- |
| `GET /v2/traders/rankings` | Ranks traders by `sharpe_ratio`, `win_rate`, `avg_return`, `median_return`, or `position_count` over `1D`, `7D`, or `30D` windows with `minPositions` filtering. |
| `GET /v2/traders` | Enriches ranked `traderIds` and powers live full-directory trader search (`?search=...`). |
| `GET /v2/positions` | Paginates verified historical positions (`openAt`, `openPrice`, `direction`, `timeBasedPerformances` for `1D`, `7D`, and `30D`). |
| `GET /v2/positions/open` | Powers the live basket open-positions table, Live Confluence Radar, and mark-to-market fallback on active trades younger than the selected horizon. |
| `GET /v2/assets` | Resolves `assetIds` into tickers, names, and asset classes (`crypto`, `equities`, `commodities`, `fx`, `indices`). |
| `GET /v2/assets/{assetId}/theses` | Surfaces live bull/bear theses (`title`, `statement`, `mustBeTrue`, `wrongIf`, `backerCount`) when clicking any asset in Open Positions or Live Confluence. |

---

## Public JSON API for Agents & Quant Workflows

CentaurCurve exposes its Rust simulation engine directly over HTTP:

```bash
curl "http://localhost:3000/api/simulate?traderIds=101,102,103&direction=long&assetClass=all&horizon=30D&positionSizePct=15&stopLossPct=15&minConfluence=2"
```

Endpoints:
- `GET /api/health` — server status & live/preview mode
- `GET /api/rankings?metric=sharpe_ratio&window=30D&minPositions=5&limit=30`
- `GET /api/traders/search?q=brandt&limit=10`
- `GET /api/simulate?traderIds=...&direction=all&assetClass=all&horizon=30D&positionSizePct=15&compounding=true&stopLossPct=15&minConfluence=1`
- `GET /api/theses?assetId=1&limit=4`

---

## Backtest Methodology

1. **Filtering:** Historical positions from the selected basket are filtered by direction (`all`, `long`, `short`) and asset class (`all`, `crypto`, `equities`, `macro`).
2. **Confluence Clustering:** When `minConfluence >= 2`, distinct-trader entries on the same `(assetId, direction)` within 48 hours are collapsed into a single signal triggered by the Nth confirming trader.
3. **Horizon Settlement:** Each signal settles at `openAt + horizon` (`1D`, `7D`, or `30D`) using Centaur's verified `timeBasedPerformances[horizon].returnPercentage`. Open positions younger than the horizon fall back to live mark-to-market `currentReturnPercentage` (`MTM`).
4. **Risk & Attribution:** Optional stop-loss capping (`-8%` to `-25%`), compounding vs. fixed-notional sizing, underwater drawdown tracking, normalized BTCUSDT daily benchmark overlay, and per-trader PnL attribution.

---

## Deploy Live in 2 Minutes (Docker / Railway / Fly.io / Render)

The included multi-stage `Dockerfile` compiles a lean static-frontend + Rust release binary (~15MB):

```bash
docker build -t centaur-curve .
docker run -p 3000:3000 -e CENTAUR_API_KEY=your_key centaur-curve
```

Or connect your GitHub repo to **Railway**, **Render**, or **Fly.io**, set `CENTAUR_API_KEY`, and deploy automatically.
