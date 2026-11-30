//! Message handling and key dispatch. State transitions are kept out of the
//! renderer so the view stays a pure function.

use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
use shapla_core::{alerts, Alert, DataSet, Holding, Note};
use shapla_data::cache::Cache;
use tokio::sync::mpsc::UnboundedSender;

use crate::model::{AppState, Page, Timeframe};

#[derive(Debug)]
pub enum Msg {
    /// Boxed so the message enum stays small on the hot channel.
    Data(Box<DataSet>),
    Refresh,
    /// Request an AI summary (only compiled with the `ai` feature).
    AiRequest,
    /// AI summary result, returned to the UI thread.
    AiSummary(String),
    /// Provider failure surfaced as a toast instead of silence.
    ProviderError(String),
}

/// Mouse: click focuses a panel, wheel moves the selection, dragging a stock
/// chart moves the crosshair. Hit rectangles come from the last render.
pub fn handle_mouse(state: &mut AppState, event: MouseEvent) {
    match event.kind {
        MouseEventKind::Down(crossterm::event::MouseButton::Left) => {
            if let Some(index) = crate::view::panel_at(state, event.column, event.row) {
                state.focus_panel = index;
                state.dirty = true;
            }
        }
        MouseEventKind::ScrollUp => move_selection(state, -1),
        MouseEventKind::ScrollDown => move_selection(state, 1),
        MouseEventKind::Drag(crossterm::event::MouseButton::Left) => {
            if state.page != Page::Stock {
                return;
            }
            let area = state
                .panel_areas
                .borrow()
                .iter()
                .find(|(index, _)| *index == 0)
                .map(|(_, rect)| *rect);
            if let Some(rect) = area {
                if event.column >= rect.x && event.column < rect.right() {
                    let inner_width = rect.width.saturating_sub(2).max(1) as usize;
                    let offset = (event.column - rect.x - 1) as usize;
                    let count = timeframe_for_zoom(state.timeframe, state.zoom).max(1);
                    state.crosshair = Some((offset * count / inner_width).min(count - 1));
                    state.dirty = true;
                }
            }
        }
        _ => {}
    }
}

/// Persist user-owned workspace state (filters and holdings).
pub fn persist_workspace(state: &AppState, cache: &Cache) {
    let _ = cache.save_setting("screener", &state.screener);
    let _ = cache.save_holdings(&state.data.holdings);
}

pub fn apply_data(state: &mut AppState, mut data: DataSet, cache: &Cache) {
    // User-owned state lives in `AppState`, not in a provider snapshot. A
    // refresh must never replace manual positions or an AI summary.
    let previous_holdings = std::mem::take(&mut state.data.holdings);
    let previous_summary = state.data.ai_summary.take();
    data.holdings.clear();
    for mut holding in previous_holdings {
        if let Some(q) = data.instruments.iter().find(|q| q.symbol == holding.symbol) {
            holding.market_price = q.price;
        }
        data.holdings.push(holding);
    }
    data.ai_summary = previous_summary;
    // A transient feed failure must not erase previously fetched real data.
    if data.news.is_empty() {
        data.news = state.data.news.clone();
    }
    if data.macro_series.is_empty() {
        data.macro_series = state.data.macro_series.clone();
    }
    if data.peers.is_empty() {
        data.peers = state.data.peers.clone();
    }
    let previous_health = state.data.health.clone();
    for fresh in data.health.iter_mut() {
        if let Some(old) = previous_health.iter().find(|h| h.name == fresh.name) {
            if matches!(old.status, shapla_core::HealthStatus::Ok)
                && !matches!(fresh.status, shapla_core::HealthStatus::Ok)
            {
                // Keep the last known-good status; note the latest attempt.
                let note = fresh.note.clone();
                fresh.status = old.status;
                fresh.note = format!("{} · last attempt: {}", old.note, note);
            }
        }
    }
    state.data = data;
    for message in shapla_core::alerts::check_all(&mut state.alerts, &state.data) {
        state.notify(message);
    }
    let _ = cache.save(&state.data);
    let _ = cache.save_alerts(&state.alerts);
    state.last_refresh = std::time::Instant::now();
    state.dirty = true;
}

pub fn handle_key(
    state: &mut AppState,
    key: KeyEvent,
    worker_tx: &UnboundedSender<Msg>,
    cache: &Cache,
) -> Result<()> {
    if key.kind != crossterm::event::KeyEventKind::Press {
        return Ok(());
    }
    let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);

    if state.command_open {
        return command_input(state, key, worker_tx, cache);
    }
    if state.search_open {
        return search_input(state, key);
    }
    if state.note_open {
        return note_input(state, key, cache);
    }

    match key.code {
        KeyCode::Char('q') if !ctrl => {
            state.quit = true;
            state.dirty = true;
        }
        KeyCode::Char(':') | KeyCode::Char('p') if ctrl || key.code == KeyCode::Char(':') => {
            state.command_open = true;
            state.command_input.clear();
            state.dirty = true;
        }
        KeyCode::Char('/') => {
            state.search_open = true;
            state.search_input.clear();
            state.dirty = true;
        }
        KeyCode::Char('?') => {
            state.page = Page::Help;
            state.dirty = true;
        }
        KeyCode::Esc => {
            if state.compare.is_some() || state.calc_text.is_some() {
                state.compare = None;
                state.calc_text = None;
                state.dirty = true;
            } else if state.page == Page::Geo && state.geo_level != shapla_geo::GeoLevel::Division {
                state.geo_level = state.geo_level.toggle_prev();
                state.dirty = true;
            } else if state.page != Page::CommandCenter {
                state.page = Page::CommandCenter;
                state.focus_panel = 0;
                state.dirty = true;
            }
        }
        KeyCode::Tab => {
            state.focus_panel = (state.focus_panel + 1) % state.page.panel_count().max(1);
            state.dirty = true;
        }
        KeyCode::BackTab => {
            let n = state.page.panel_count().max(1);
            state.focus_panel = (state.focus_panel + n - 1) % n;
            state.dirty = true;
        }
        KeyCode::Char('S') | KeyCode::Char('s')
            if key.modifiers.contains(KeyModifiers::SHIFT) || key.code == KeyCode::Char('S') =>
        {
            state.page = Page::Sources;
            state.focus_panel = 0;
            state.dirty = true;
        }
        KeyCode::Char(c) if c.is_ascii_digit() => {
            if state.page == Page::Geo && c != '0' {
                let i = c.to_digit(10).unwrap_or(1) as usize - 1;
                state.toggle_layer(i);
            } else if let Some(page) = Page::from_key(c) {
                state.page = page;
                state.focus_panel = 0;
                state.dirty = true;
            }
        }
        KeyCode::Char('t') => {
            state.themes.cycle();
            state.notify(format!("Theme: {}", state.current_theme().name));
        }
        KeyCode::Char('m') => {
            use shapla_core::format::NumberMode;
            state.number_mode = match state.number_mode {
                NumberMode::Indian => NumberMode::International,
                NumberMode::International => NumberMode::Indian,
            };
            state.notify(format!("Number mode: {:?}", state.number_mode));
        }
        KeyCode::Char('r') => {
            let _ = worker_tx.send(Msg::Refresh);
            state.notify("Refresh requested");
        }
        KeyCode::Char('[') => {
            state.timeframe = state.timeframe.prev();
            state.dirty = true;
        }
        KeyCode::Char(']') => {
            state.timeframe = state.timeframe.next();
            state.dirty = true;
        }
        KeyCode::Char('c') => {
            state.chart_type = (state.chart_type + 1) % 4;
            state.dirty = true;
        }
        KeyCode::Char('i') => {
            let next = state.show_indicators.iter().position(|v| !v).unwrap_or(0);
            state.show_indicators[next] = !state.show_indicators[next];
            state.notify(format!("Indicator slot {} toggled", next + 1));
        }
        KeyCode::Char('+') | KeyCode::Char('=') => {
            state.zoom = (state.zoom + 1).min(5);
            state.dirty = true;
        }
        KeyCode::Char('-') | KeyCode::Char('_') => {
            state.zoom = state.zoom.saturating_sub(1);
            state.dirty = true;
        }
        KeyCode::Char('x') => {
            state.crosshair = if state.crosshair.is_some() {
                None
            } else {
                Some(0)
            };
            state.dirty = true;
        }
        KeyCode::Char('v') if state.page == Page::Geo => {
            state.geo_level = state.geo_level.toggle();
            state.dirty = true;
        }
        KeyCode::Char('w') => {
            let symbol = state.selected_stock.clone();
            if !state.watchlist.contains(&symbol) {
                state.watchlist.push(symbol.clone());
                state.notify(format!("Added {} to watchlist", symbol));
            } else {
                state.notify(format!("{} already watched", symbol));
            }
            let _ = cache.save_setting("watchlist", &state.watchlist);
        }
        KeyCode::Char('s') => {
            state.screener.sort_asc = !state.screener.sort_asc;
            persist_workspace(state, cache);
            state.notify(format!(
                "Sort {}",
                if state.screener.sort_asc {
                    "ascending"
                } else {
                    "descending"
                }
            ));
        }
        KeyCode::Char('f') => {
            state.notify("Filter: press / to search, then enter a value");
        }
        KeyCode::Char('e') => match crate::export::write_for_page(state) {
            Ok(path) => state.notify(format!("Exported {}", path.display())),
            Err(e) => state.notify(format!("Export failed: {}", e)),
        },
        KeyCode::Char('Q') => {
            state.page = Page::Quant;
            state.focus_panel = 0;
            state.dirty = true;
        }
        KeyCode::Char('R') => {
            state.page = Page::Research;
            state.focus_panel = 0;
            state.dirty = true;
        }
        KeyCode::Char('A') => {
            state.page = Page::Analysis;
            state.focus_panel = 0;
            state.dirty = true;
        }
        KeyCode::Char('a') if state.page == Page::Portfolio => {
            if let Some(alert) = state.alerts.get_mut(state.alert_index) {
                alert.enabled = !alert.enabled;
                let label = alert.label.clone();
                let enabled = alert.enabled;
                let _ = cache.save_alerts(&state.alerts);
                state.notify(format!(
                    "{} {}",
                    if enabled { "armed" } else { "muted" },
                    label
                ));
            }
        }
        KeyCode::Char('n') if ctrl => {
            state.note_open = true;
            state.note_key = state.selected_stock.clone();
            state.note_text = state
                .notes
                .iter()
                .find(|n| n.key == state.note_key)
                .map(|n| n.body.clone())
                .unwrap_or_default();
            state.dirty = true;
        }
        KeyCode::Down | KeyCode::Char('j') => move_selection(state, 1),
        KeyCode::Up | KeyCode::Char('k') => move_selection(state, -1),
        KeyCode::Left | KeyCode::Char('h') => move_horizontal(state, -1),
        KeyCode::Right | KeyCode::Char('l') => move_horizontal(state, 1),
        KeyCode::Enter => drill_in(state),
        _ => {}
    }
    Ok(())
}

fn first_upazila_index(state: &AppState, district_index: usize) -> usize {
    let name = state
        .data
        .districts
        .get(district_index)
        .map(|d| shapla_geo::canonical_name(&d.name))
        .unwrap_or_default();
    shapla_geo::features(shapla_geo::GeoLevel::Upazila)
        .iter()
        .position(|f| {
            f.district
                .as_deref()
                .is_some_and(|d| shapla_geo::canonical_name(d) == name)
        })
        .unwrap_or(0)
}

fn parent_district_index(state: &AppState) -> usize {
    let parent = shapla_geo::features(shapla_geo::GeoLevel::Upazila)
        .get(state.geo_upazila_index)
        .and_then(|f| f.district.as_deref())
        .map(shapla_geo::canonical_name)
        .unwrap_or_default();
    state
        .data
        .districts
        .iter()
        .position(|d| shapla_geo::canonical_name(&d.name) == parent)
        .unwrap_or(0)
}

fn move_selection(state: &mut AppState, delta: i32) {
    if state.page == Page::Portfolio && state.focus_panel == 2 {
        let n = state.alerts.len().max(1);
        state.alert_index = (state.alert_index as i32 + delta).rem_euclid(n as i32) as usize;
        state.dirty = true;
        return;
    }
    if state.page == Page::Geo {
        match state.geo_level {
            shapla_geo::GeoLevel::Division => {
                let n = shapla_geo::division_names(&state.data.districts)
                    .len()
                    .max(1);
                state.geo_division_index =
                    (state.geo_division_index as i32 + delta).rem_euclid(n as i32) as usize;
            }
            shapla_geo::GeoLevel::District => {
                let n = state.data.districts.len().max(1);
                state.geo_index = (state.geo_index as i32 + delta).rem_euclid(n as i32) as usize;
            }
            shapla_geo::GeoLevel::Upazila => {
                let n = shapla_geo::features(shapla_geo::GeoLevel::Upazila)
                    .len()
                    .max(1);
                state.geo_upazila_index =
                    (state.geo_upazila_index as i32 + delta).rem_euclid(n as i32) as usize;
                state.geo_index = parent_district_index(state);
            }
        }
        state.dirty = true;
        return;
    }
    let len = match state.page {
        Page::Markets | Page::CommandCenter => state.data.instruments.len(),
        Page::Stock => state.data.instruments.len(),
        Page::Screener => state.data.instruments.len(),
        Page::News | Page::Analysis | Page::Quant | Page::Research => state.data.news.len(),
        Page::CalendarBrief => state.data.calendar.len(),
        Page::Portfolio => state.data.holdings.len(),
        Page::Geo => state.data.districts.len(),
        Page::Sources => state.data.health.len(),
        Page::FixedIncomeFx | Page::Macro => state.data.rates.len(),
        Page::Help => 1,
    };
    let idx = &mut state.instrument_index;
    *idx = (*idx as i32 + delta).rem_euclid(len.max(1) as i32) as usize;
    match state.page {
        Page::Markets | Page::CommandCenter | Page::Stock => state.mover_index = *idx,
        Page::Geo => state.geo_index = *idx,
        Page::News => state.news_index = *idx,
        Page::CalendarBrief => state.calendar_index = *idx,
        Page::Portfolio => state.portfolio_index = *idx,
        _ => {}
    }
    if state.page == Page::Stock {
        if let Some(q) = state.data.instruments.get(*idx) {
            state.selected_stock = q.symbol.clone();
        }
    }
    state.dirty = true;
}

fn move_horizontal(state: &mut AppState, delta: i32) {
    match state.page {
        Page::Geo => {
            match state.geo_level {
                shapla_geo::GeoLevel::Division => {
                    let n = shapla_geo::division_names(&state.data.districts)
                        .len()
                        .max(1);
                    state.geo_division_index =
                        (state.geo_division_index as i32 + delta).rem_euclid(n as i32) as usize;
                }
                shapla_geo::GeoLevel::District => {
                    let n = state.data.districts.len().max(1);
                    state.geo_index =
                        (state.geo_index as i32 + delta).rem_euclid(n as i32) as usize;
                }
                shapla_geo::GeoLevel::Upazila => {
                    let n = shapla_geo::features(shapla_geo::GeoLevel::Upazila)
                        .len()
                        .max(1);
                    state.geo_upazila_index =
                        (state.geo_upazila_index as i32 + delta).rem_euclid(n as i32) as usize;
                    state.geo_index = parent_district_index(state);
                }
            }
            state.dirty = true;
        }
        Page::Stock | Page::Markets => {
            if delta > 0 {
                state.timeframe = state.timeframe.next()
            } else {
                state.timeframe = state.timeframe.prev()
            }
            state.dirty = true;
        }
        _ => {}
    }
}

fn drill_in(state: &mut AppState) {
    match state.page {
        Page::Markets | Page::CommandCenter => {
            if let Some(q) = state.data.instruments.get(state.instrument_index) {
                state.selected_stock = q.symbol.clone();
                state.page = Page::Stock;
                state.focus_panel = 0;
            }
        }
        Page::Geo => match state.geo_level {
            shapla_geo::GeoLevel::Division => {
                let divisions = shapla_geo::division_names(&state.data.districts);
                let division = divisions
                    .get(state.geo_division_index)
                    .cloned()
                    .unwrap_or_default();
                if let Some(i) = state
                    .data
                    .districts
                    .iter()
                    .position(|d| d.division == division)
                {
                    state.geo_index = i;
                    state.instrument_index = i;
                }
                state.geo_level = shapla_geo::GeoLevel::District;
                state.notify(format!("Drilled into {}", division));
            }
            shapla_geo::GeoLevel::District => {
                let index = state.geo_index;
                state.geo_upazila_index = first_upazila_index(state, index);
                state.geo_level = shapla_geo::GeoLevel::Upazila;
                state.notify("Drilled into upazila view");
            }
            shapla_geo::GeoLevel::Upazila => {
                let parent = parent_district_index(state);
                let Some(d) = state.data.districts.get(parent).cloned() else {
                    state.notify("No district data available");
                    return;
                };
                let tickers = d.linked_tickers.clone();
                if let Some(sym) = tickers.first() {
                    state.selected_stock = sym.clone();
                    state.page = Page::Stock;
                } else {
                    state.notify(format!("{}: {}", d.name, d.sectors));
                }
            }
        },
        Page::Portfolio => {
            if let Some(h) = state.data.holdings.get(state.portfolio_index) {
                state.selected_stock = h.symbol.clone();
                state.page = Page::Stock;
            }
        }
        Page::News => {
            if let Some(item) = state.data.news.get(state.news_index) {
                if let Some(tag) = item.tags.first() {
                    if state.data.instruments.iter().any(|q| q.symbol == *tag) {
                        state.selected_stock = tag.clone();
                        state.page = Page::Stock;
                    }
                }
            }
        }
        _ => {}
    }
    state.dirty = true;
}

fn command_input(
    state: &mut AppState,
    key: KeyEvent,
    worker_tx: &UnboundedSender<Msg>,
    cache: &Cache,
) -> Result<()> {
    match key.code {
        KeyCode::Esc => {
            state.command_open = false;
            state.dirty = true;
        }
        KeyCode::Backspace => {
            state.command_input.pop();
            state.dirty = true;
        }
        KeyCode::Enter => {
            let cmd = state.command_input.trim().to_string();
            state.command_open = false;
            execute_command(state, &cmd, worker_tx, cache)?;
        }
        KeyCode::Char(c) => {
            state.command_input.push(c);
            state.dirty = true;
        }
        _ => {}
    }
    Ok(())
}

fn execute_command(
    state: &mut AppState,
    cmd: &str,
    worker_tx: &UnboundedSender<Msg>,
    cache: &Cache,
) -> Result<()> {
    let mut parts = cmd.split_whitespace();
    let verb = parts.next().unwrap_or("").to_ascii_lowercase();
    let arg = parts.collect::<Vec<_>>().join(" ");
    match verb.as_str() {
        "q" | "quit" | "exit" => state.quit = true,
        "stock" => {
            if let Some(q) = state
                .data
                .instruments
                .iter()
                .find(|q| q.symbol.eq_ignore_ascii_case(&arg))
            {
                state.selected_stock = q.symbol.clone();
                state.page = Page::Stock;
                state.notify(format!("Opened {}", q.symbol));
            } else {
                state.notify(format!("Unknown ticker: {}", arg));
            }
        }
        "goto" | "page" => {
            let p = match arg.to_ascii_lowercase().as_str() {
                "home" | "cmd" | "command" | "1" => Page::CommandCenter,
                "mkt" | "markets" | "2" => Page::Markets,
                "stock" | "3" => Page::Stock,
                "scr" | "screener" | "4" => Page::Screener,
                "fx" | "fi" | "fixed" | "5" => Page::FixedIncomeFx,
                "macro" | "6" => Page::Macro,
                "geo" | "map" | "7" => Page::Geo,
                "news" | "filings" | "8" => Page::News,
                "port" | "portfolio" | "9" => Page::Portfolio,
                "cal" | "brief" | "0" => Page::CalendarBrief,
                "src" | "sources" => Page::Sources,
                "help" => Page::Help,
                _ => {
                    state.notify(format!("Unknown page: {}", arg));
                    return Ok(());
                }
            };
            state.page = p;
            state.focus_panel = 0;
            state.notify(format!("Page: {}", p.title()));
        }
        "fx" => {
            state.page = Page::FixedIncomeFx;
            state.notify("Fixed Income & FX");
        }
        "theme" => {
            if state.themes.by_name(&arg) {
                state.notify(format!("Theme: {}", arg));
            } else {
                state.notify(format!("Unknown theme: {}", arg));
            }
        }
        "watch" => {
            let sym = arg.to_ascii_uppercase();
            if state.data.instruments.iter().any(|q| q.symbol == sym)
                && !state.watchlist.contains(&sym)
            {
                state.watchlist.push(sym.clone());
                state.notify(format!("Watching {}", sym));
                let _ = cache.save_setting("watchlist", &state.watchlist);
            }
        }
        "note" | "notes" => {
            state.note_open = true;
            state.note_key = if arg.is_empty() {
                state.selected_stock.clone()
            } else {
                arg.to_ascii_uppercase()
            };
            state.note_text = state
                .notes
                .iter()
                .find(|n| n.key == state.note_key)
                .map(|n| n.body.clone())
                .unwrap_or_default();
        }
        "refresh" | "r" => {
            let _ = worker_tx.send(Msg::Refresh);
            state.notify("Refreshing…");
        }
        "alert" => {
            if arg.is_empty() {
                state.page = Page::Portfolio;
                state.notify("Alerts — use: alert LABEL|index:DSEX > 5500");
            } else {
                match arg.split_once('|') {
                    Some((label, condition)) => match alerts::parse(condition) {
                        Ok(_) => {
                            let alert = Alert {
                                label: label.trim().to_string(),
                                condition: condition.trim().to_string(),
                                enabled: true,
                                triggered: false,
                            };
                            state.alerts.push(alert);
                            let _ = cache.save_alerts(&state.alerts);
                            state.notify(format!("Alert added: {}", label.trim()));
                        }
                        Err(e) => state.notify(format!("Invalid alert condition: {}", e)),
                    },
                    None => state.notify("Use: alert LABEL|condition"),
                }
            }
        }
        "alerts" => {
            if arg.eq_ignore_ascii_case("reset") {
                for alert in &mut state.alerts {
                    alert.triggered = false;
                }
                let _ = cache.save_alerts(&state.alerts);
                state.notify("Alerts re-armed");
            } else {
                state.page = Page::Portfolio;
                state.focus_panel = 2;
            }
        }
        "unwatch" => {
            let sym = arg.to_ascii_uppercase();
            let before = state.watchlist.len();
            state.watchlist.retain(|s| s != &sym);
            if state.watchlist.len() < before {
                let _ = cache.save_setting("watchlist", &state.watchlist);
                state.notify(format!("Removed {} from watchlist", sym));
            } else {
                state.notify(format!("{} is not watched", sym));
            }
        }
        "filter" => {
            let mut parts = arg.split_whitespace();
            let key = parts.next().unwrap_or("").to_ascii_lowercase();
            let rest = parts.collect::<Vec<_>>().join(" ");
            match key.as_str() {
                "clear" => {
                    state.screener = crate::model::ScreenerFilters::default();
                    state.notify("Filters cleared");
                }
                "sector" | "category" => {
                    let value = if rest.is_empty() {
                        "All".to_string()
                    } else {
                        let is_sector = key == "sector";
                        match state.data.instruments.iter().find(|q| {
                            if is_sector {
                                q.sector.eq_ignore_ascii_case(&rest)
                            } else {
                                q.category.eq_ignore_ascii_case(&rest)
                            }
                        }) {
                            Some(q) => {
                                if is_sector {
                                    q.sector.clone()
                                } else {
                                    q.category.clone()
                                }
                            }
                            None => {
                                state.notify(format!("Unknown {}: {}", key, rest));
                                return Ok(());
                            }
                        }
                    };
                    if key == "sector" {
                        state.screener.sector = value;
                    } else {
                        state.screener.category = value;
                    }
                    state.notify(format!("{} filter updated", key));
                }
                "pe" | "p/e" => {
                    let mut nums = rest.split_whitespace();
                    let min = nums.next().and_then(|s| s.parse::<f64>().ok());
                    let max = nums.next().and_then(|s| s.parse::<f64>().ok());
                    match (min, max) {
                        (Some(min), None) => {
                            state.screener.min_pe = min.max(0.0);
                            state.screener.max_pe = 1000.0;
                        }
                        (Some(min), Some(max)) if max >= min => {
                            state.screener.min_pe = min.max(0.0);
                            state.screener.max_pe = max;
                        }
                        _ => {
                            state.notify("Use: filter pe MIN [MAX]");
                            return Ok(());
                        }
                    }
                    state.notify("P/E filter updated");
                }
                "yield" => match rest.parse::<f64>() {
                    Ok(v) if v.is_finite() && v >= 0.0 => {
                        state.screener.min_yield = v;
                        state.notify("Yield filter updated");
                    }
                    _ => state.notify("Use: filter yield PERCENT"),
                },
                _ => state.notify("filter: sector X · category X · pe MIN [MAX] · yield N · clear"),
            }
            persist_workspace(state, cache);
        }
        "sort" => {
            let mut parts = arg.split_whitespace();
            let col = parts.next().and_then(|s| s.parse::<usize>().ok());
            let desc = parts.next().unwrap_or("").eq_ignore_ascii_case("desc");
            match col {
                Some(c) if (1..=5).contains(&c) => {
                    state.screener.sort_col = c - 1;
                    state.screener.sort_asc = !desc;
                    state.notify(format!(
                        "Sort column {} {}",
                        c,
                        if desc { "desc" } else { "asc" }
                    ));
                    persist_workspace(state, cache);
                }
                _ => state.notify("sort: 1..5 [asc|desc]"),
            }
        }
        "buy" => {
            let parts: Vec<&str> = arg.split_whitespace().collect();
            let symbol = parts.first().copied().unwrap_or("").to_ascii_uppercase();
            let qty = parts.get(1).and_then(|s| s.parse::<f64>().ok());
            let price = parts.get(2).and_then(|s| s.parse::<f64>().ok());
            match qty {
                Some(q) if q.is_finite() && q > 0.0 => {
                    if let Some(quote) = state.data.instruments.iter().find(|q| q.symbol == symbol)
                    {
                        let last = price.unwrap_or(quote.price);
                        if last <= 0.0 || !last.is_finite() {
                            state.notify("Invalid price");
                            return Ok(());
                        }
                        if let Some(h) = state.data.holdings.iter_mut().find(|h| h.symbol == symbol)
                        {
                            let total = h.quantity + q;
                            h.avg_cost = (h.quantity * h.avg_cost + q * last) / total;
                            h.quantity = total;
                        } else {
                            state.data.holdings.push(Holding {
                                symbol: symbol.clone(),
                                quantity: q,
                                avg_cost: last,
                                market_price: quote.price,
                            });
                        }
                        persist_workspace(state, cache);
                        state.notify(format!("Bought {} {} @ {:.2}", symbol, q, last));
                    } else {
                        state.notify(format!("Unknown ticker: {}", symbol));
                    }
                }
                _ => state.notify("buy: SYMBOL QUANTITY [PRICE]"),
            }
        }
        "sell" => {
            let parts: Vec<&str> = arg.split_whitespace().collect();
            let symbol = parts.first().copied().unwrap_or("").to_ascii_uppercase();
            let qty = parts.get(1).and_then(|s| s.parse::<f64>().ok());
            match qty {
                Some(q) if q.is_finite() && q > 0.0 => {
                    if let Some(h) = state.data.holdings.iter_mut().find(|h| h.symbol == symbol) {
                        if q > h.quantity {
                            state.notify("Cannot sell more than held");
                        } else {
                            h.quantity -= q;
                            if h.quantity <= 1e-9 {
                                state.data.holdings.retain(|h| h.symbol != symbol);
                            }
                            persist_workspace(state, cache);
                            state.notify(format!("Sold {} {}", symbol, q));
                        }
                    } else {
                        state.notify(format!("No position in {}", symbol));
                    }
                }
                _ => state.notify("sell: SYMBOL QUANTITY"),
            }
        }
        "export" => {
            let kind = if arg.is_empty() {
                "brief"
            } else {
                arg.as_str()
            };
            match crate::export::write(state, kind) {
                Ok(path) => state.notify(format!("Exported {}", path.display())),
                Err(e) => state.notify(format!("Export failed: {}", e)),
            }
        }
        "site" => match crate::site_io::write(state) {
            Ok(path) => state.notify(format!("Site: {}", path)),
            Err(e) => state.notify(format!("site: {}", e)),
        },
        "dataset" => match crate::dataset_io::write(state) {
            Ok(path) => state.notify(format!("Dataset {} written", path.display())),
            Err(e) => state.notify(format!("dataset: {}", e)),
        },
        "report" => {
            let text = shapla_core::research_report::generate(&state.data.indices);
            let dir = state.data_dir.join("reports");
            match std::fs::create_dir_all(&dir)
                .map_err(|e| e.to_string())
                .and_then(|_| {
                    let name = format!(
                        "{}_index_research.md",
                        chrono::Utc::now().format("%Y-%m-%d")
                    );
                    let path = dir.join(name);
                    std::fs::write(&path, text)
                        .map(|_| path)
                        .map_err(|e| e.to_string())
                }) {
                Ok(path) => state.notify(format!("Research report: {}", path.display())),
                Err(e) => state.notify(format!("report: {}", e)),
            }
        }
        "paper" => match crate::paper::record(state) {
            Ok((day, count)) => state.notify(format!(
                "Paper ledger {}: {} signals sealed · {} record(s)",
                day.date,
                day.signals.len(),
                count
            )),
            Err(e) => state.notify(format!("paper: {}", e)),
        },
        "ai" => {
            if !state.ai_enabled {
                state.notify("AI summaries are off — build with --features ai and pass --ai");
            } else if state.ai_busy {
                state.notify("AI summary already in flight");
            } else {
                state.ai_busy = true;
                let _ = worker_tx.send(Msg::AiRequest);
                state.notify("Requesting AI summary (AI-generated)");
            }
        }
        "calc" => {
            let parts: Vec<&str> = arg.split_whitespace().collect();
            let symbol = parts.first().copied().unwrap_or("").to_ascii_uppercase();
            let amount = parts.get(1).and_then(|s| s.parse::<f64>().ok());
            match (
                state.data.instruments.iter().find(|q| q.symbol == symbol),
                amount,
            ) {
                (Some(q), Some(amount)) if amount.is_finite() && amount > 0.0 => {
                    let shares = amount / q.price;
                    let breakeven =
                        shapla_core::analytics::net_breakeven_price(q.price, Default::default());
                    let days = shapla_core::analytics::days_to_exit(amount, q.turnover, 0.15);
                    state.calc_text = Some(format!(
                        "{} @ {:.2}\nAllocation  ৳{}\nShares      {:.0}\nBreakeven   {}\nDays to exit @15% participation  {}\nSettlement  T+2 (equity) · Z T+3\nMargin eligibility  unavailable (no feed)\n\nVerified frictions: brokerage 0.50%/side\nExchange 0.025% · CDBL 0.015% · IPF 0.0001%\nAIT 0.05%/side · CGT 15% above ৳50L\nSource: config/regimes.yaml (2026 regime).",
                        q.symbol,
                        q.price,
                        shapla_core::format::integer(amount, state.number_mode),
                        shares,
                        breakeven.map(|v| format!("{:.3}", v)).unwrap_or_else(|| "unavailable".into()),
                        days.map(|v| format!("{:.2} days", v)).unwrap_or_else(|| "unavailable".into()),
                    ));
                }
                _ => state.notify("calc: SYMBOL BDT_AMOUNT"),
            }
        }
        "compare" => {
            let parts: Vec<String> = arg
                .split_whitespace()
                .map(|s| s.to_ascii_uppercase())
                .collect();
            if parts.len() == 2
                && state.data.instruments.iter().any(|q| q.symbol == parts[0])
                && state.data.instruments.iter().any(|q| q.symbol == parts[1])
            {
                state.compare = Some((parts[0].clone(), parts[1].clone()));
            } else {
                state.notify("compare: SYM1 SYM2");
            }
        }
        "stress" => {
            state.stress = match arg.to_ascii_lowercase().as_str() {
                "tbill" | "rates" => crate::model::StressScenario::TBillShock,
                "fx" | "bdt" => crate::model::StressScenario::BdtDepreciation,
                "bank" | "liquidity" => crate::model::StressScenario::BankLiquidityCrunch,
                "" | "off" | "base" | "none" => crate::model::StressScenario::None,
                _ => {
                    state.notify("stress: off | tbill | fx | bank");
                    return Ok(());
                }
            };
            state.page = Page::Portfolio;
            state.notify(format!("Scenario: {}", state.stress.label()));
        }
        "help" => state.page = Page::Help,
        _ => state.notify(format!("Unknown command: {}", cmd)),
    }
    state.dirty = true;
    Ok(())
}

fn search_input(state: &mut AppState, key: KeyEvent) -> Result<()> {
    match key.code {
        KeyCode::Esc => {
            state.search_open = false;
            state.dirty = true;
        }
        KeyCode::Backspace => {
            state.search_input.pop();
            state.dirty = true;
        }
        KeyCode::Enter => {
            let needle = state.search_input.to_ascii_uppercase();
            if let Some(q) = state
                .data
                .instruments
                .iter()
                .find(|q| q.symbol.contains(&needle))
            {
                state.selected_stock = q.symbol.clone();
                state.page = Page::Stock;
                state.notify(format!("Opened {}", q.symbol));
            } else {
                state.notify(format!("No match for {}", needle));
            }
            state.search_open = false;
            state.dirty = true;
        }
        KeyCode::Char(c) => {
            state.search_input.push(c);
            state.dirty = true;
        }
        _ => {}
    }
    Ok(())
}

fn note_input(state: &mut AppState, key: KeyEvent, cache: &Cache) -> Result<()> {
    match key.code {
        KeyCode::Esc => {
            state.notes.retain(|n| n.key != state.note_key);
            state.notes.push(Note {
                key: state.note_key.clone(),
                body: state.note_text.clone(),
            });
            let _ = cache.save_note(&state.note_key, &state.note_text);
            state.note_open = false;
            state.notify(format!("Note saved for {}", state.note_key));
        }
        KeyCode::Backspace => {
            state.note_text.pop();
            state.dirty = true;
        }
        KeyCode::Enter => {
            state.note_text.push('\n');
            state.dirty = true;
        }
        KeyCode::Char(c) => {
            state.note_text.push(c);
            state.dirty = true;
        }
        _ => {}
    }
    Ok(())
}

/// Import `symbol,quantity,avg_cost` rows. A header is detected explicitly;
/// invalid rows are skipped and counted rather than becoming zero holdings.
pub fn load_portfolio_from_csv(
    data: &mut DataSet,
    path: &std::path::Path,
) -> Result<(usize, usize)> {
    let text = std::fs::read_to_string(path)?;
    let mut holdings = Vec::new();
    let mut skipped = 0usize;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let cols: Vec<&str> = line.split(',').collect();
        if cols.len() < 3 {
            skipped += 1;
            continue;
        }
        let symbol = cols[0].trim();
        let qty = cols[1].trim().parse::<f64>();
        let cost = cols[2].trim().parse::<f64>();
        let (qty, cost) = match (qty, cost) {
            (Ok(q), Ok(c)) if q.is_finite() && c.is_finite() && q > 0.0 && c > 0.0 => (q, c),
            // An explicit textual header (e.g. "symbol,quantity,avg_cost") is
            // not an error; any other unparsable row is.
            _ if symbol.eq_ignore_ascii_case("symbol") => continue,
            _ => {
                skipped += 1;
                continue;
            }
        };
        let price = data
            .instruments
            .iter()
            .find(|q| q.symbol == symbol)
            .map(|q| q.price)
            .unwrap_or(cost);
        holdings.push(Holding {
            symbol: symbol.to_string(),
            quantity: qty,
            avg_cost: cost,
            market_price: price,
        });
    }
    let imported = holdings.len();
    if !holdings.is_empty() {
        data.holdings = holdings;
    }
    Ok((imported, skipped))
}

pub fn timeframe_for_zoom(tf: Timeframe, zoom: usize) -> usize {
    (tf.candle_count() / (zoom + 1)).max(12)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AppState;
    use shapla_data::mock::{build_snapshot, default_notes};

    #[test]
    fn refresh_keeps_manual_positions_and_ai_summary() {
        let mut state = AppState::new(
            build_snapshot(0),
            default_notes(),
            true,
            false,
            false,
            false,
        );
        state.data.holdings[0].quantity = 999.0;
        state.data.ai_summary = Some("AI-generated summary".into());
        let dir = std::env::temp_dir().join(format!("shapla-refresh-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let cache = Cache::open(dir.join("cache.sqlite")).unwrap();
        apply_data(&mut state, build_snapshot(1), &cache);
        assert_eq!(state.data.holdings[0].quantity, 999.0);
        assert_eq!(
            state.data.ai_summary.as_deref(),
            Some("AI-generated summary")
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
