//! Render one TUI page to plain text from committed real fixtures.
//!
//! ```bash
//! cargo run -p shapla-app --example snapshot > assets/shapla-preview.txt
//! SHAPLA_PAGE=R cargo run -p shapla-app --example snapshot
//! ```
//!
//! Uses the DSE snapshot fixture, index history, BB rates and RSS headlines so
//! the preview shows the same real panels as the live app, without network.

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

    // Real DSE snapshot and index history fixtures.
    let snapshot = include_str!("../../../tests/fixtures/dse_snapshot.json");
    let history = include_str!("../../../tests/fixtures/dse_index_history.json");
    if let Ok(parsed) = shapla_data::dse::parse_snapshot(snapshot, &[]) {
        data = shapla_data::dse::apply_snapshot(parsed);
        if let Ok((dates, values)) = shapla_data::dse::parse_history_points(history) {
            if let Some(dsex) = data.indices.iter_mut().find(|i| i.symbol == "DSEX") {
                dsex.history_dates = dates;
                dsex.history = values;
            }
        }
    }

    // Real Bangladesh Bank FX and treasury fixtures.
    if let Ok(fx) = shapla_data::bb::parse_exchange_rates(include_str!(
        "../../../tests/fixtures/bb_exchange_rates.html"
    )) {
        let mut rates = vec![shapla_core::Rate {
            name: "USD/BDT".into(),
            value: fx.usd_bdt,
            change: 0.0,
            unit: "BDT".into(),
            history: vec![],
            source: "BB fixture".into(),
        }];
        rates.extend(fx.cross.into_iter().map(|(name, value)| shapla_core::Rate {
            name,
            value,
            change: 0.0,
            unit: "BDT".into(),
            history: vec![],
            source: "BB fixture".into(),
        }));
        data.rates = rates;
    }
    data.curve =
        shapla_data::bb::parse_treasury(include_str!("../../../tests/fixtures/bb_treasury.html"));
    data.calendar = shapla_data::bb::parse_auction_calendar(include_str!(
        "../../../tests/fixtures/bb_auction_calendar.html"
    ));

    // Real RSS headlines.
    let tbs = include_str!("../../../tests/fixtures/tbs_economy.xml");
    let ds = include_str!("../../../tests/fixtures/dailystar_frontpage.xml");
    let mut news = shapla_data::rss::parse_feed(tbs, "TBS Economy").unwrap_or_default();
    news.extend(shapla_data::rss::parse_feed(ds, "Daily Star").unwrap_or_default());
    data.news = news;

    // Real World Bank GDP and CPI series.
    for (file, name, unit) in [
        ("wb_gdp.json", "GDP growth", "%"),
        ("wb_cpi.json", "CPI inflation", "%"),
    ] {
        let text = if file == "wb_gdp.json" {
            include_str!("../../../tests/fixtures/wb_gdp.json")
        } else {
            include_str!("../../../tests/fixtures/wb_cpi.json")
        };
        if let Ok(rows) = shapla_data::worldbank::parse_indicator(text) {
            let bgd: Vec<(String, f64)> = rows
                .iter()
                .filter(|(c, _, _)| c == "BGD")
                .map(|(_, y, v)| (y.clone(), *v))
                .collect();
            if !bgd.is_empty() {
                data.macro_series.push(MacroSeries {
                    name: name.into(),
                    unit: unit.into(),
                    years: bgd.iter().map(|(y, _)| y.clone()).collect(),
                    values: bgd.iter().map(|(_, v)| *v).collect(),
                    source: "World Bank fixture".into(),
                });
            }
        }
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
