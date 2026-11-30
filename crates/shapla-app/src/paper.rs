//! Paper-trading ledger persistence. Pure hashing lives in `shapla-core`.

use std::{fs, path::Path};

use shapla_core::paper::{sealed_day, verify_chain, PaperDay, PaperSignal, GENESIS};

use crate::model::AppState;

fn ledger_path(state: &AppState) -> std::path::PathBuf {
    state.data_dir.join("paper").join("ledger.jsonl")
}

/// Load and validate the existing ledger. An invalid chain is an error:
/// recording must never silently repair history.
pub fn load(path: &Path) -> Result<Vec<PaperDay>, String> {
    if !path.exists() {
        return Ok(vec![]);
    }
    let text = fs::read_to_string(path).map_err(|e| format!("read ledger: {}", e))?;
    let mut days = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let d: PaperDay = serde_json::from_str(line)
            .map_err(|e| format!("line {}: invalid record: {}", i + 1, e))?;
        days.push(d);
    }
    if !verify_chain(&days) {
        return Err("hash chain broken — ledger not modified".into());
    }
    Ok(days)
}

/// Build today's long-only signals from the live snapshot. Only the top
/// decile by cross-sectional turnover and composite score is recorded; this
/// is a research signal, not an executable order.
pub fn signals(state: &AppState) -> Vec<PaperSignal> {
    let sectors = shapla_core::quant::sector_analytics(&state.data.instruments);
    let mut ranks: Vec<f64> = state.data.instruments.iter().map(|q| q.turnover).collect();
    ranks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = ranks.len().max(1);
    let mut scored: Vec<(f64, &shapla_core::Quote)> = state
        .data
        .instruments
        .iter()
        .filter_map(|q| {
            let pct = ranks.partition_point(|v| *v < q.turnover) as f64 / n as f64 * 100.0;
            if pct < 90.0 {
                return None;
            }
            let rs = sectors
                .iter()
                .find(|s| s.name == q.sector)
                .map(|s| s.weighted_return)
                .unwrap_or(0.0);
            shapla_core::quant::composite_score(q, pct, rs).map(|s| (s, q))
        })
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    scored
        .into_iter()
        .take(10)
        .map(|(score, q)| PaperSignal {
            symbol: q.symbol.clone(),
            score,
            price: q.price,
            change_pct: q.change_pct,
            turnover: q.turnover,
            reason: "top_decile_liquidity:composite_alpha".into(),
        })
        .collect()
}

/// Append one dated record. Refuses duplicate dates and broken chains.
pub fn record(state: &AppState) -> Result<(PaperDay, usize), String> {
    let path = ledger_path(state);
    let days = load(&path)?;
    let date = state
        .data
        .session_date
        .clone()
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| chrono::Utc::now().format("%Y-%m-%d").to_string());
    if days.iter().any(|d| d.date == date) {
        return Err(format!(
            "{} already recorded — one record per session",
            date
        ));
    }
    let regime = shapla_core::backtest::latest_regime()
        .map(|r| r.id.clone())
        .unwrap_or_else(|| "unknown".into());
    let prev = days
        .last()
        .map(|d| d.hash.clone())
        .unwrap_or_else(|| GENESIS.into());
    let data_as_of = state.data.as_of.clone().unwrap_or_default();
    let day = sealed_day(
        date,
        data_as_of,
        chrono::Utc::now().to_rfc3339(),
        regime,
        signals(state),
        prev,
    );
    let dir = path
        .parent()
        .ok_or_else(|| "invalid ledger path".to_string())?;
    fs::create_dir_all(dir).map_err(|e| format!("create ledger dir: {}", e))?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .map_err(|e| format!("open ledger: {}", e))?;
    use std::io::Write;
    writeln!(
        file,
        "{}",
        serde_json::to_string(&day).map_err(|e| e.to_string())?
    )
    .map_err(|e| format!("write ledger: {}", e))?;
    Ok((day, days.len() + 1))
}

/// Ledger status for the research page.
pub fn status(state: &AppState) -> (usize, bool) {
    match load(&ledger_path(state)) {
        Ok(days) => (days.len(), true),
        Err(_) => (0, false),
    }
}
