//! Page renderers. Every function is a pure render of `AppState`.

pub mod analysis;
pub mod calendar;
pub mod command_center;
pub mod fixed_income;
pub mod geo;
pub mod help;
pub mod macro_page;
pub mod markets;
pub mod news;
pub mod portfolio;
pub mod quant;
pub mod research;
pub mod screener;
pub mod sources;
pub mod stock;

use shapla_core::format::{self, NumberMode};

/// Map a series to a compact unicode sparkline.
/// Aggregate RSS tags into treemap-ready topics.
///
/// `LIVE` is a feed marker, not a topic, so it is excluded. Square-root
/// weighting stops one frequent tag from swallowing the whole treemap.
pub fn topic_mentions(news: &[shapla_core::NewsItem], limit: usize) -> Vec<(String, f64, f64)> {
    let mut counts: std::collections::BTreeMap<String, (usize, f64)> =
        std::collections::BTreeMap::new();
    for n in news {
        for tag in &n.tags {
            if tag.eq_ignore_ascii_case("LIVE") {
                continue;
            }
            let e = counts.entry(tag.clone()).or_insert((0, 0.0));
            e.0 += 1;
            e.1 += n.sentiment;
        }
    }
    let mut rows: Vec<_> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1 .0.cmp(&a.1 .0).then_with(|| a.0.cmp(&b.0)));
    rows.into_iter()
        .take(limit)
        .map(|(tag, (count, sent))| {
            let avg = sent / count as f64;
            // A small non-zero floor keeps neutral topics visibly distinct.
            let change = if avg.abs() < 0.005 { 0.0 } else { avg * 4.0 };
            (tag, change, (count as f64).sqrt())
        })
        .collect()
}

pub fn sparkline(values: &[f64], width: usize) -> String {
    if values.is_empty() || width == 0 {
        return String::new();
    }
    let step = (values.len() / width.max(1)).max(1);
    let sample: Vec<f64> = values.iter().step_by(step).take(width).copied().collect();
    let min = sample.iter().copied().fold(f64::INFINITY, f64::min);
    let max = sample.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).max(1e-9);
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    sample
        .iter()
        .map(|v| {
            let i = (((v - min) / span) * 7.0).round().clamp(0.0, 7.0) as usize;
            BARS[i]
        })
        .collect()
}

pub fn money(v: f64, mode: NumberMode) -> String {
    format::bdt(v, mode)
}

pub fn pct(v: f64) -> String {
    format::pct_symbol(v, 2)
}
