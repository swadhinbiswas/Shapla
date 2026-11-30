use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_ui::{draw, panels};

use crate::{
    model::AppState,
    pages::{money, pct},
};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(10),
        Constraint::Length(10),
    ])
    .split(area);
    let total_value: f64 = state.data.holdings.iter().map(|h| h.market_value()).sum();
    let total_cost: f64 = state
        .data
        .holdings
        .iter()
        .map(|h| h.quantity * h.avg_cost)
        .sum();
    let pnl = total_value - total_cost;
    let summary = vec![
        Span::styled(
            "  PORTFOLIO  ",
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("Value {}  ", money(total_value, state.number_mode)),
            Style::default().fg(t.text),
        ),
        Span::styled(
            format!("Cost {}  ", money(total_cost, state.number_mode)),
            Style::default().fg(t.muted),
        ),
        Span::styled(
            format!("P&L {}  ", money(pnl, state.number_mode)),
            Style::default().fg(t.change_color(pnl)),
        ),
        Span::styled(
            format!(
                "{}  ",
                pct(if total_cost == 0.0 {
                    0.0
                } else {
                    pnl / total_cost * 100.0
                })
            ),
            Style::default().fg(t.change_color(pnl)),
        ),
        Span::styled(
            format!("Watchlist: {}", state.watchlist.join(", ")),
            Style::default().fg(t.teal),
        ),
    ];
    let mut summary = summary;
    // Scenario impact is an explicit assumption, never presented as a forecast.
    let stressed: f64 = state
        .data
        .holdings
        .iter()
        .map(|h| {
            let sector = state
                .data
                .instruments
                .iter()
                .find(|q| q.symbol == h.symbol)
                .map(|q| q.sector.as_str())
                .unwrap_or("Other");
            h.market_value() * state.stress.sector_factor(sector)
        })
        .sum();
    let dividend = if !state.data.holdings.is_empty()
        && state.data.holdings.iter().all(|h| {
            state
                .data
                .instruments
                .iter()
                .find(|q| q.symbol == h.symbol)
                .and_then(|q| q.yield_pct)
                .is_some()
        }) {
        let annual: f64 = state
            .data
            .holdings
            .iter()
            .map(|h| {
                let y = state
                    .data
                    .instruments
                    .iter()
                    .find(|q| q.symbol == h.symbol)
                    .and_then(|q| q.yield_pct)
                    .unwrap_or(0.0);
                h.market_value() * y / 100.0
            })
            .sum();
        format!("Div/yr {}", money(annual, state.number_mode))
    } else {
        "Div/yr: requires dividend feed".to_string()
    };
    summary.push(Span::styled(
        format!(
            " SCENARIO {} → {} ({:+.1}%) · {} ",
            state.stress.label(),
            money(stressed, state.number_mode),
            if total_value > 0.0 {
                (stressed / total_value - 1.0) * 100.0
            } else {
                0.0
            },
            dividend
        ),
        Style::default().fg(if state.stress == crate::model::StressScenario::None {
            t.muted
        } else {
            t.warning
        }),
    ));
    frame.render_widget(
        Paragraph::new(Line::from(summary)).style(Style::default().bg(t.panel)),
        rows[0],
    );
    let mid = Layout::horizontal([Constraint::Percentage(58), Constraint::Min(30)]).split(rows[1]);
    let bot = Layout::horizontal([Constraint::Percentage(50), Constraint::Min(30)]).split(rows[2]);
    render_holdings(frame, mid[0], state);
    render_exposure(frame, mid[1], state);
    render_alerts(frame, bot[0], state);
    render_notes(frame, bot[1], state);
}

fn render_holdings(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Holdings", Some(("CSV import via :import", t.muted)), t),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut lines = vec![Line::from(vec![
        Span::styled(format!("{:<12}", "TICKER"), Style::default().fg(t.gold)),
        Span::styled(format!("{:>8}", "QTY"), Style::default().fg(t.gold)),
        Span::styled(format!("{:>9}", "AVG"), Style::default().fg(t.gold)),
        Span::styled(format!("{:>9}", "LAST"), Style::default().fg(t.gold)),
        Span::styled(format!("{:>12}", "VALUE"), Style::default().fg(t.gold)),
        Span::styled(format!("{:>11}", "P&L"), Style::default().fg(t.gold)),
    ])];
    if state.data.holdings.is_empty() {
        for symbol in &state.watchlist {
            if let Some(q) = state.data.instruments.iter().find(|q| &q.symbol == symbol) {
                lines.push(Line::from(vec![
                    Span::styled(format!("{:<12}", q.symbol), Style::default().fg(t.gold)),
                    Span::styled(format!("{:>8}", "n/a"), Style::default().fg(t.border)),
                    Span::styled(format!("{:>9}", "n/a"), Style::default().fg(t.border)),
                    Span::styled(format!("{:>9.2}", q.price), Style::default().fg(t.text)),
                    Span::styled(
                        format!("{:>12}", "no position"),
                        Style::default().fg(t.muted),
                    ),
                    Span::styled(
                        format!("{:>11}", pct(q.change_pct)),
                        Style::default().fg(t.change_color(q.change_pct)),
                    ),
                ]));
            }
        }
        lines.push(Line::from(Span::styled(
            "Watchlist only: use :buy SYM QTY [PRICE] or --import positions.csv",
            Style::default().fg(t.warning),
        )));
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }
    for (i, h) in state.data.holdings.iter().enumerate() {
        let sel = i == state.portfolio_index;
        let base = if sel {
            Style::default().bg(t.panel)
        } else {
            Style::default()
        };
        lines.push(Line::from(vec![
            Span::styled(format!("{:<12}", h.symbol), base.fg(t.gold)),
            Span::styled(format!("{:>8.0}", h.quantity), base.fg(t.text)),
            Span::styled(format!("{:>9.2}", h.avg_cost), base.fg(t.muted)),
            Span::styled(format!("{:>9.2}", h.market_price), base.fg(t.text)),
            Span::styled(
                format!("{:>12}", money(h.market_value(), state.number_mode)),
                base.fg(t.text),
            ),
            Span::styled(
                format!(
                    "{:>11} {}",
                    money(h.pnl(), state.number_mode),
                    pct(h.pnl_pct())
                ),
                base.fg(t.change_color(h.pnl())),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_exposure(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title(
            "Sector exposure",
            Some((
                if state.data.holdings.is_empty() {
                    "watchlist mix"
                } else {
                    "holdings"
                },
                t.muted,
            )),
            t,
        ),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let watchlist_only = state.data.holdings.is_empty();
    let mut sectors: std::collections::BTreeMap<String, f64> = std::collections::BTreeMap::new();
    if watchlist_only {
        let total = state.watchlist.len().max(1) as f64;
        for symbol in &state.watchlist {
            let sector = state
                .data
                .instruments
                .iter()
                .find(|q| &q.symbol == symbol)
                .map(|q| q.sector.clone())
                .unwrap_or_else(|| "Other".into());
            *sectors.entry(sector).or_insert(0.0) += 1.0 / total;
        }
    } else {
        let total: f64 = state
            .data
            .holdings
            .iter()
            .map(|h| h.market_value())
            .sum::<f64>()
            .max(1.0);
        for h in &state.data.holdings {
            let sector = state
                .data
                .instruments
                .iter()
                .find(|q| q.symbol == h.symbol)
                .map(|q| q.sector.clone())
                .unwrap_or("Other".into());
            *sectors.entry(sector).or_insert(0.0) += h.market_value() / total;
        }
    }
    let mut rows: Vec<_> = sectors.into_iter().collect();
    rows.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    for (i, (sector, weight)) in rows.iter().take(inner.height as usize / 2).enumerate() {
        let y = inner.y + i as u16 * 2;
        if y + 1 >= inner.bottom() {
            break;
        }
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(format!("{:<14}", sector), Style::default().fg(t.text)),
                Span::styled(
                    format!("{:>6.1}%", weight * 100.0),
                    Style::default().fg(t.gold),
                ),
            ])),
            Rect {
                x: inner.x,
                y,
                width: inner.width,
                height: 1,
            },
        );
        draw::mini_bar(
            frame.buffer_mut(),
            Rect {
                x: inner.x,
                y: y + 1,
                width: inner.width,
                height: 1,
            },
            *weight,
            t.teal,
            t.border,
        );
    }
}

fn render_alerts(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let fired = state.alerts.iter().filter(|a| a.triggered).count();
    let badge = format!("{}/{} fired · e toggles", fired, state.alerts.len());
    let block = panels::panel(
        panels::title("Alerts", Some((&badge, t.muted)), t),
        state.focused(2),
        t,
    );
    crate::view::record_panel(state, 2, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let lines: Vec<Line> = state
        .alerts
        .iter()
        .enumerate()
        .take(inner.height as usize)
        .map(|(i, a)| {
            let selected = i == state.alert_index;
            let base = if selected {
                Style::default().bg(t.panel).fg(t.text)
            } else {
                Style::default().fg(t.text)
            };
            Line::from(vec![
                Span::styled(
                    if a.enabled { "[x] " } else { "[ ] " },
                    base.fg(if a.enabled { t.teal } else { t.border }),
                ),
                Span::styled(format!("{:<24}", crate::view::truncate(&a.label, 23)), base),
                Span::styled(crate::view::truncate(&a.condition, 18), base.fg(t.muted)),
                Span::styled(
                    if a.triggered { " FIRED" } else { "" },
                    base.fg(if a.triggered { t.warning } else { t.muted }),
                ),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_notes(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Notes", Some(("Ctrl+N edit", t.muted)), t),
        state.focused(3),
        t,
    );
    crate::view::record_panel(state, 3, area);
    frame.render_widget(&block, area);
    let lines: Vec<Line> = state
        .notes
        .iter()
        .map(|n| {
            Line::from(vec![
                Span::styled(format!("{:<12}", n.key), Style::default().fg(t.gold)),
                Span::styled(
                    crate::view::truncate(
                        n.body.lines().next().unwrap_or(""),
                        area.width.saturating_sub(18) as usize,
                    ),
                    Style::default().fg(t.muted),
                ),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), block.inner(area));
}
