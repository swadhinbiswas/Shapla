//! Render a 160×45 demo screen to stdout as plain text.
//!
//! ```bash
//! cargo run -p shapla-app --example snapshot > assets/shapla-preview.txt
//! ```
//!
//! Uses saved RSS/World Bank fixtures so the preview shows the same derived
//! analysis panels as the live app, without requiring network access.
//! Use `SHAPLA_PAGE=7` to capture a different page (1–0 or A as in the TUI).

use ratatui::{backend::TestBackend, Terminal};
use shapla_app::model::{AppState, Page};
use shapla_core::MacroSeries;
use shapla_data::empty::empty_snapshot;

fn main() {
    let page = std::env::var("SHAPLA_PAGE")
        .ok()
        .and_then(|s| s.parse::<char>().ok())
        .and_then(Page::from_key)
        .unwrap_or(Page::CommandCenter);

    let mut data = empty_snapshot();
    let tbs = include_str!("../../../tests/fixtures/tbs_economy.xml");
    let ds = include_str!("../../../tests/fixtures/dailystar_frontpage.xml");
    let mut news = shapla_data::rss::parse_feed(tbs, "TBS Economy").unwrap_or_default();
    news.extend(shapla_data::rss::parse_feed(ds, "Daily Star").unwrap_or_default());
    data.news = news;

    let gdp = shapla_data::worldbank::parse_indicator(include_str!(
        "../../../tests/fixtures/wb_gdp.json"
    ))
    .unwrap_or_default();
    let bgd: Vec<(String, f64)> = gdp
        .iter()
        .filter(|(c, _, _)| c == "BGD")
        .map(|(_, y, v)| (y.clone(), *v))
        .collect();
    if !bgd.is_empty() {
        data.macro_series.push(MacroSeries {
            name: "GDP growth".into(),
            unit: "%".into(),
            years: bgd.iter().map(|(y, _)| y.clone()).collect(),
            values: bgd.iter().map(|(_, v)| *v).collect(),
            source: "World Bank fixture".into(),
        });
    }

    let mut state = AppState::new(data, vec![], false, false, false, false);
    state.page = page;
    let mut terminal = Terminal::new(TestBackend::new(160, 45)).unwrap();
    terminal
        .draw(|f| shapla_app::view::render(f, &state))
        .unwrap();
    let buffer = terminal.backend().buffer();
    for y in 0..buffer.area.height {
        let line: String = (0..buffer.area.width)
            .map(|x| buffer[(x, y)].symbol())
            .collect();
        println!("{}", line.trim_end());
    }
}
