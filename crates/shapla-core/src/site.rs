//! Static HTML dashboard rendered from a real `DataSet`.
//!
//! No JavaScript framework, no build step, no synthetic data. The page is a
//! single self-contained file suitable for GitHub Pages or a local browser.

use crate::{backtest, quant, DataSet};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn sparkline(values: &[f64], width: f64, height: f64) -> String {
    if values.len() < 2 {
        return String::new();
    }
    let (mut lo, mut hi) = (f64::MAX, f64::MIN);
    for &v in values {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    let span = (hi - lo).max(1e-9);
    let mut pts = String::new();
    for (i, &v) in values.iter().enumerate() {
        let x = i as f64 / (values.len() - 1) as f64 * width;
        let y = height - (v - lo) / span * height;
        if i == 0 {
            pts.push_str(&format!("{:.1},{:.1}", x, y));
        } else {
            pts.push_str(&format!(" {:.1},{:.1}", x, y));
        }
    }
    format!(
        "<svg viewBox=\"0 0 {w} {h}\" class=\"spark\" preserveAspectRatio=\"none\"><polyline points=\"{p}\" fill=\"none\" stroke=\"currentColor\" stroke-width=\"1.5\"/></svg>",
        w = width,
        h = height,
        p = pts,
    )
}

pub fn render(data: &DataSet, report_url: &str) -> String {
    let regime = backtest::latest_regime();
    let regime_id = regime.map(|r| r.id.as_str()).unwrap_or("unknown");
    let verified = if backtest::verified() {
        "VERIFIED"
    } else {
        "UNVERIFIED"
    };
    let as_of = data.as_of.clone().unwrap_or_else(|| "unknown".into());
    let m = quant::microstructure(data);

    let dsex = data.indices.iter().find(|i| i.symbol == "DSEX");
    let (dsex_value, dsex_change, dsex_spark) = match dsex {
        Some(i) => (
            format!("{:.2}", i.value),
            format!("{:+.2}%", i.change_pct),
            sparkline(&i.history, 320.0, 60.0),
        ),
        None => ("n/a".into(), "n/a".into(), String::new()),
    };

    let sectors = quant::sector_analytics(&data.instruments);
    let mut sector_rows = String::new();
    for s in sectors.iter().take(12) {
        sector_rows.push_str(&format!(
            "<tr><td>{}</td><td>{:.1}%</td><td>{:+.2}%</td><td>{}</td></tr>",
            esc(&s.name),
            s.liquidity_share,
            s.weighted_return,
            s.members
        ));
    }

    let mut turnover_ranks: Vec<f64> = data.instruments.iter().map(|q| q.turnover).collect();
    turnover_ranks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = turnover_ranks.len().max(1);
    let mut ranked: Vec<(&crate::Quote, f64)> = data
        .instruments
        .iter()
        .filter_map(|q| {
            let rank = turnover_ranks.partition_point(|v| *v < q.turnover);
            let liq = rank as f64 / n as f64 * 100.0;
            let rs = sectors
                .iter()
                .find(|s| s.name == q.sector)
                .map(|s| s.weighted_return)
                .unwrap_or(0.0);
            quant::composite_score(q, liq, rs).map(|score| (q, score))
        })
        .collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut alpha_rows = String::new();
    for (q, score) in ranked.iter().take(10) {
        alpha_rows.push_str(&format!(
            "<tr><td>{}</td><td>{:.1}</td><td>{:+.2}%</td><td>{:.0}%</td></tr>",
            esc(&q.symbol),
            score,
            q.change_pct,
            quant::instrument_metrics(q).close_position.unwrap_or(0.0) * 100.0
        ));
    }

    let breadth = m
        .breadth_ratio
        .map(|v| format!("{:.1}%", v * 100.0))
        .unwrap_or_else(|| "n/a".into());
    let thrust = m
        .thrust_pct
        .map(|v| format!("{:+.1}%", v))
        .unwrap_or_else(|| "n/a".into());
    let velocity = m
        .turnover_velocity_bps
        .map(|v| format!("{:.2} bps", v))
        .unwrap_or_else(|| "n/a".into());
    let ticket = m
        .avg_trade_bdt
        .map(|v| format!("{:.0} BDT", v))
        .unwrap_or_else(|| "n/a".into());
    let vwap = m
        .vwap_proxy
        .map(|v| format!("{:.2}", v))
        .unwrap_or_else(|| "n/a".into());

    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Shapla: Bangladesh market dashboard</title>
<style>
:root {{ color-scheme: dark; }}
body {{ font-family: -apple-system, Segoe UI, Roboto, sans-serif; margin: 2rem auto; max-width: 1100px; padding: 0 1rem; background: #0b1020; color: #e6eaf2; }}
h1 {{ font-size: 1.6rem; margin: 0; }}
h2 {{ margin-top: 2rem; border-bottom: 1px solid #2a324a; padding-bottom: .3rem; }}
.badge {{ display: inline-block; padding: .2rem .6rem; border-radius: .4rem; font-size: .8rem; font-weight: 700; background: #1f7a5a; color: #fff; margin-left: .5rem; }}
table {{ width: 100%; border-collapse: collapse; margin: .5rem 0; font-size: .9rem; }}
th, td {{ padding: .35rem .6rem; text-align: left; border-bottom: 1px solid #1e2740; }}
th {{ color: #9fb3d9; font-weight: 600; }}
.num {{ text-align: right; font-variant-numeric: tabular-nums; }}
.grid {{ display: grid; grid-template-columns: repeat(auto-fit, minmax(150px, 1fr)); gap: .6rem; margin: .8rem 0; }}
.card {{ background: #121a30; border: 1px solid #1e2740; border-radius: .6rem; padding: .8rem 1rem; }}
.card .label {{ color: #9fb3d9; font-size: .75rem; text-transform: uppercase; letter-spacing: .04em; }}
.card .value {{ font-size: 1.25rem; font-weight: 700; margin-top: .2rem; }}
.spark {{ width: 100%; height: 60px; color: #5ec8ff; }}
.meta {{ color: #9fb3d9; font-size: .85rem; margin-top: .5rem; }}
a {{ color: #5ec8ff; }}
.disclaimer {{ margin-top: 2rem; padding: .8rem; background: #1a1208; border: 1px solid #4a3a1a; border-radius: .6rem; color: #e0c080; font-size: .85rem; }}
</style>
</head>
<body>
<h1>Shapla: Bangladesh market intelligence <span class="badge">{verified}</span></h1>
<p class="meta">As of {as_of} · Regime {regime} · {n} instruments · {m} sectors</p>

<h2>Market</h2>
<div class="grid">
  <div class="card"><div class="label">DSEX</div><div class="value">{dsex_value}</div><div class="meta">{dsex_change}</div></div>
  <div class="card"><div class="label">Breadth ratio</div><div class="value">{breadth}</div></div>
  <div class="card"><div class="label">Breadth thrust</div><div class="value">{thrust}</div></div>
  <div class="card"><div class="label">Turnover velocity</div><div class="value">{velocity}</div></div>
  <div class="card"><div class="label">Avg ticket</div><div class="value">{ticket}</div></div>
  <div class="card"><div class="label">VWAP proxy</div><div class="value">{vwap}</div></div>
</div>
{spark}

<h2>Sector liquidity (turnover-weighted)</h2>
<table>
<thead><tr><th>Sector</th><th class="num">Liquidity share</th><th class="num">Weighted return</th><th class="num">Members</th></tr></thead>
<tbody>{sector_rows}</tbody>
</table>

<h2>Cross-sectional alpha (top 10)</h2>
<table>
<thead><tr><th>Ticker</th><th class="num">Score</th><th class="num">Change</th><th class="num">Close in range</th></tr></thead>
<tbody>{alpha_rows}</tbody>
</table>

<h2>Research</h2>
<p>Deflated Sharpe gate is not met on one year of public data (36.55% probability of a positive true Sharpe). See the
<a href="{report_url}">generated research report</a> for the negative result and the
<a href="paper/2026-11-30_bangladesh_index_signals.md">working paper</a>.</p>
<p>Pre-registered experiments, backtest engine, risk lab and paper-trading ledger are in the Rust terminal (<code>shapla-app</code>).</p>

<div class="disclaimer">
Research only: not investment advice. Market data may be delayed, incomplete or unofficial.
Verified rule values are in <a href="docs/REGIME_SOURCES.md">docs/REGIME_SOURCES.md</a>.
Past performance does not guarantee future results; full capital loss is possible.
</div>
</body>
</html>
"#,
        verified = verified,
        as_of = esc(&as_of),
        regime = esc(regime_id),
        n = data.instruments.len(),
        m = sectors.len(),
        dsex_value = dsex_value,
        dsex_change = dsex_change,
        spark = dsex_spark,
        breadth = breadth,
        thrust = thrust,
        velocity = velocity,
        ticket = ticket,
        vwap = vwap,
        sector_rows = sector_rows,
        alpha_rows = alpha_rows,
        report_url = report_url,
    )
}
