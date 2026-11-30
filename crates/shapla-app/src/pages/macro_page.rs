use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_ui::{draw, panels};

use crate::{model::AppState, pages::sparkline, view::truncate};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let rows = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(12),
        Constraint::Length(12),
    ])
    .split(area);

    // Header only shows values that came from a real series.
    let mut spans = vec![Span::styled(
        "  MACRO  ",
        Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
    )];
    for name in [
        "CPI inflation",
        "GDP growth",
        "RMG exports",
        "Credit growth",
        "NPL ratio",
    ] {
        if let Some(s) = state.data.macro_series.iter().find(|s| s.name == name) {
            let last = s.values.last().copied().unwrap_or(0.0);
            spans.push(Span::styled(
                format!(
                    "{} {:.2}{}  ",
                    name.split(' ').next().unwrap_or(name),
                    last,
                    if s.unit == "%" { "%" } else { "" }
                ),
                Style::default().fg(t.text),
            ));
        }
    }
    if spans.len() == 1 {
        spans.push(Span::styled(
            "  macro feeds not available  ",
            Style::default().fg(t.muted),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.panel)),
        rows[0],
    );

    let mid = Layout::horizontal([Constraint::Percentage(58), Constraint::Min(30)]).split(rows[1]);
    let bot = Layout::horizontal([Constraint::Percentage(50), Constraint::Min(30)]).split(rows[2]);
    render_series(frame, mid[0], state);
    render_latest(frame, mid[1], state);
    render_context(frame, bot[0], state);
    render_peers(frame, bot[1], state);
}

fn render_series(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Key series", Some(("World Bank · real", t.teal)), t),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    if state.data.macro_series.is_empty() {
        frame.render_widget(Paragraph::new("No macro series available"), inner);
        return;
    }
    // Draw the first series as a larger braille curve, then list the rest.
    if let Some(first) = state.data.macro_series.first() {
        let chart = Rect {
            x: inner.x,
            y: inner.y + 1,
            width: inner.width,
            height: inner.height.saturating_sub(2),
        };
        draw::braille_line(frame.buffer_mut(), chart, &first.values, t.teal, t.muted);
    }
    let lines: Vec<Line> = state
        .data
        .macro_series
        .iter()
        .take(inner.height.saturating_sub(2) as usize)
        .map(|s| {
            let last = s.values.last().copied().unwrap_or(0.0);
            Line::from(vec![
                Span::styled(
                    format!("{:<18}", truncate(&s.name, 17)),
                    Style::default().fg(t.text),
                ),
                Span::styled(
                    format!("{:>8.2} {:<5}", last, s.unit),
                    Style::default().fg(t.gold),
                ),
                Span::styled(
                    format!(
                        " {}",
                        sparkline(&s.values, 10.min(inner.width.saturating_sub(34) as usize))
                    ),
                    Style::default().fg(t.teal),
                ),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_latest(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Latest print", Some(("real", t.muted)), t),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut lines = Vec::new();
    for s in &state.data.macro_series {
        let last = s.values.last().copied().unwrap_or(0.0);
        let prev = s.values.iter().rev().nth(1).copied().unwrap_or(last);
        let arrow = if last >= prev { "▲" } else { "▼" };
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<18}", truncate(&s.name, 17)),
                Style::default().fg(t.text),
            ),
            Span::styled(format!("{:>8.2}", last), Style::default().fg(t.gold)),
            Span::styled(
                format!("  {}", arrow),
                Style::default().fg(if last >= prev { t.up } else { t.down }),
            ),
        ]));
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "No published macro values in feed",
            Style::default().fg(t.muted),
        )));
    }
    if let Some(s) = state.data.macro_series.first() {
        lines.push(Line::from(Span::styled(
            format!("source: {}", s.source),
            Style::default().fg(t.muted),
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_context(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("News context", Some(("derived from headlines", t.muted)), t),
        state.focused(2),
        t,
    );
    crate::view::record_panel(state, 2, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut counts: std::collections::BTreeMap<String, (usize, f64)> =
        std::collections::BTreeMap::new();
    for n in &state.data.news {
        for tag in &n.tags {
            let e = counts.entry(tag.clone()).or_insert((0, 0.0));
            e.0 += 1;
            e.1 += n.sentiment;
        }
    }
    let mut rows: Vec<_> = counts.into_iter().collect();
    rows.sort_by_key(|a| std::cmp::Reverse(a.1 .0));
    if rows.is_empty() {
        frame.render_widget(
            Paragraph::new("Trade and fiscal data require an EPB/NBR feed"),
            inner,
        );
        return;
    }
    let lines: Vec<Line> = rows
        .iter()
        .take(inner.height as usize)
        .map(|(tag, (count, sent))| {
            let avg = *sent / *count as f64;
            Line::from(vec![
                Span::styled(
                    format!("{:<18}", truncate(&format!("{} mentions", tag), 17)),
                    Style::default().fg(t.text),
                ),
                Span::styled(format!("{:>3}", count), Style::default().fg(t.gold)),
                Span::styled(
                    format!("  {:+.2}", avg),
                    Style::default().fg(t.change_color(avg)),
                ),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_peers(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Peer comparison", Some(("World Bank · live", t.teal)), t),
        state.focused(3),
        t,
    );
    crate::view::record_panel(state, 3, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut lines = vec![Line::from(vec![
        Span::styled(format!("{:<12}", "COUNTRY"), Style::default().fg(t.gold)),
        Span::styled(format!("{:>8}", "GDP%"), Style::default().fg(t.gold)),
        Span::styled(format!("{:>8}", "CPI%"), Style::default().fg(t.gold)),
        Span::styled("  FX", Style::default().fg(t.gold)),
    ])];
    for p in &state.data.peers {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<12}", p.name),
                Style::default().fg(if p.code == "BGD" { t.gold } else { t.text }),
            ),
            Span::styled(
                format!(
                    "{:>8}",
                    p.gdp_growth
                        .map(|v| format!("{:.2}", v))
                        .unwrap_or("n/a".into())
                ),
                Style::default().fg(t.text),
            ),
            Span::styled(
                format!(
                    "{:>8}",
                    p.cpi.map(|v| format!("{:.2}", v)).unwrap_or("n/a".into())
                ),
                Style::default().fg(t.text),
            ),
            Span::styled("  n/a", Style::default().fg(t.muted)),
        ]));
    }
    if state.data.peers.is_empty() {
        lines.push(Line::from(Span::styled(
            "Requires World Bank API",
            Style::default().fg(t.muted),
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}
