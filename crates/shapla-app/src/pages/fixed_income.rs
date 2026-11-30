use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_ui::{draw, panels};

use crate::{model::AppState, pages::sparkline, view::truncate};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let rows = Layout::vertical([Constraint::Percentage(48), Constraint::Min(10)]).split(area);
    let top = Layout::horizontal([Constraint::Percentage(56), Constraint::Min(30)]).split(rows[0]);
    let bot = Layout::horizontal([
        Constraint::Percentage(34),
        Constraint::Percentage(33),
        Constraint::Min(24),
    ])
    .split(rows[1]);

    render_curve(frame, top[0], state);
    render_rates(frame, top[1], state);
    render_auctions(frame, bot[0], state);
    render_fx(frame, bot[1], state);
    render_liquidity(frame, bot[2], state);
}

fn render_curve(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let real = !state.data.rates.is_empty();
    let block = panels::panel(
        panels::title(
            if real { "Yield curve" } else { "Rates context" },
            Some((
                if real {
                    "Bangladesh Bank"
                } else {
                    "World Bank · real"
                },
                t.muted,
            )),
            t,
        ),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    if real {
        let bars: Vec<(&str, u64)> = state
            .data
            .curve
            .iter()
            .map(|p| (p.tenor.as_str(), (p.yield_pct * 10.0) as u64))
            .collect();
        let chart = ratatui::widgets::BarChart::default()
            .bar_width(2)
            .bar_gap(1)
            .data(&bars)
            .bar_style(Style::default().fg(t.teal))
            .value_style(Style::default().fg(t.background).bg(t.teal))
            .label_style(Style::default().fg(t.muted));
        frame.render_widget(chart, inner);
    } else if let Some(s) = state.data.macro_series.first() {
        let chart = Rect {
            x: inner.x,
            y: inner.y + 1,
            width: inner.width,
            height: inner.height.saturating_sub(2),
        };
        draw::braille_line(frame.buffer_mut(), chart, &s.values, t.gold, t.muted);
        frame.render_widget(
            Paragraph::new(Line::from(vec![Span::styled(
                format!(" {} ({}) — yield curve requires BB feed", s.name, s.source),
                Style::default().fg(t.muted),
            )])),
            inner,
        );
    } else {
        frame.render_widget(Paragraph::new("No yield or macro feed available"), inner);
    }
}

fn render_rates(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title(
            if state.data.rates.is_empty() {
                "Macro series"
            } else {
                "Policy & money rates"
            },
            Some((
                if state.data.rates.is_empty() {
                    "World Bank"
                } else {
                    "real"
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
    let lines: Vec<Line> = if state.data.rates.is_empty() {
        state
            .data
            .macro_series
            .iter()
            .take(inner.height as usize)
            .map(|s| {
                Line::from(vec![
                    Span::styled(
                        format!("{:<17}", truncate(&s.name, 16)),
                        Style::default().fg(t.muted),
                    ),
                    Span::styled(
                        format!("{:>8.2}", s.values.last().copied().unwrap_or(0.0)),
                        Style::default().fg(t.text),
                    ),
                    Span::styled(
                        format!(" {}", sparkline(&s.values, 8)),
                        Style::default().fg(t.teal),
                    ),
                ])
            })
            .collect()
    } else {
        state
            .data
            .rates
            .iter()
            .take(inner.height as usize)
            .map(|r| {
                Line::from(vec![
                    Span::styled(format!("{:<17}", r.name), Style::default().fg(t.muted)),
                    Span::styled(
                        format!("{:>8.2} {:<5}", r.value, r.unit),
                        Style::default().fg(t.text),
                    ),
                    Span::styled(
                        format!(" {}", sparkline(&r.history, 8)),
                        Style::default().fg(t.teal),
                    ),
                ])
            })
            .collect()
    };
    let mut lines = lines;
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "No rate feed available",
            Style::default().fg(t.muted),
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_auctions(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("T-bill auctions", Some(("no feed", t.warning)), t),
        state.focused(2),
        t,
    );
    crate::view::record_panel(state, 2, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut lines = vec![Line::from(Span::styled(
        "Auction results require a Bangladesh Bank feed.",
        Style::default().fg(t.muted),
    ))];
    let tags: Vec<_> = state
        .data
        .news
        .iter()
        .filter(|n| {
            n.tags
                .iter()
                .any(|x| x == "RATES" || x == "FIXED" || x == "GDP")
        })
        .take(inner.height.saturating_sub(1) as usize)
        .collect();
    for n in tags {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<6}", truncate(&n.source, 5)),
                Style::default().fg(t.teal),
            ),
            Span::styled(
                truncate(&n.headline, inner.width.saturating_sub(10) as usize),
                Style::default().fg(t.text),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_fx(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title(
            if state.data.rates.is_empty() {
                "Signal tape"
            } else {
                "USD/BDT"
            },
            Some((
                if state.data.rates.is_empty() {
                    "derived"
                } else {
                    "90d"
                },
                t.muted,
            )),
            t,
        ),
        state.focused(3),
        t,
    );
    crate::view::record_panel(state, 3, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    if let Some(usd) = state.data.rates.iter().find(|r| r.name == "USD/BDT") {
        let n = state.timeframe.index_points(state.zoom);
        let points: Vec<f64> = usd.history.iter().rev().take(n).rev().copied().collect();
        if points.len() > 1 {
            draw::braille_line(frame.buffer_mut(), inner, &points, t.gold, t.muted);
        }
        frame.render_widget(Paragraph::new(format!("{:.2} — FX feed", usd.value)), inner);
    } else if state.data.news.len() > 1 {
        let values: Vec<f64> = state.data.news.iter().rev().map(|n| n.sentiment).collect();
        draw::braille_line(frame.buffer_mut(), inner, &values, t.teal, t.muted);
        frame.render_widget(Paragraph::new("Headline tone — FX requires BB feed"), inner);
    } else {
        frame.render_widget(Paragraph::new("No FX or headline feed available"), inner);
    }
}

fn render_liquidity(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Liquidity context", Some(("real", t.muted)), t),
        state.focused(4),
        t,
    );
    crate::view::record_panel(state, 4, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut lines: Vec<Line> = Vec::new();
    for s in &state.data.macro_series {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<18}", truncate(&s.name, 17)),
                Style::default().fg(t.muted),
            ),
            Span::styled(
                format!(
                    "{:>8.2} {}",
                    s.values.last().copied().unwrap_or(0.0),
                    s.unit
                ),
                Style::default().fg(t.gold),
            ),
        ]));
    }
    lines.push(Line::from(Span::styled(
        "Reserves/remittance require BB feed.",
        Style::default().fg(t.muted),
    )));
    frame.render_widget(Paragraph::new(lines), inner);
}
