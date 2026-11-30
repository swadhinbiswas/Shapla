use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::Style,
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_ui::panels;

use crate::{model::AppState, pages::pct};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let rows = Layout::vertical([Constraint::Min(10), Constraint::Length(12)]).split(area);
    let cols = Layout::horizontal([Constraint::Percentage(62), Constraint::Min(30)]).split(rows[0]);
    render_stream(frame, cols[0], state);
    render_filings(frame, cols[1], state);
    render_bottom(frame, rows[1], state);
}

fn render_stream(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("News stream", Some(("RSS · headlines only", t.muted)), t),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let width = inner.width.saturating_sub(12) as usize;
    let lines: Vec<Line> = state
        .data
        .news
        .iter()
        .take(inner.height as usize)
        .enumerate()
        .map(|(i, n)| {
            let sel = i == state.news_index;
            let base = if sel {
                Style::default().bg(t.panel)
            } else {
                Style::default()
            };
            let sent = if n.sentiment > 0.3 {
                "▲"
            } else if n.sentiment < -0.3 {
                "▼"
            } else {
                "─"
            };
            Line::from(vec![
                Span::styled(format!("{:<5}", n.time), base.fg(t.muted)),
                Span::styled(if n.important { "★ " } else { "  " }, base.fg(t.gold)),
                Span::styled(crate::view::truncate(&n.headline, width), base.fg(t.text)),
                Span::styled(format!("  {}", sent), base.fg(t.change_color(n.sentiment))),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_filings(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title(
            "Filings & notices",
            Some((
                if state.data.filings.is_empty() {
                    "headline proxy"
                } else {
                    "PSI / BSEC"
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
    let source = if state.data.filings.is_empty() {
        state.data.news.iter().collect::<Vec<_>>()
    } else {
        state.data.filings.iter().collect::<Vec<_>>()
    };
    let lines: Vec<Line> = source
        .into_iter()
        .take(inner.height as usize)
        .map(|n| {
            Line::from(vec![
                Span::styled(format!("{:<5} ", n.time), Style::default().fg(t.muted)),
                Span::styled(format!("{:<14}", n.source), Style::default().fg(t.teal)),
                Span::styled(
                    crate::view::truncate(&n.headline, inner.width.saturating_sub(22) as usize),
                    Style::default().fg(t.text),
                ),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_bottom(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let cols = Layout::horizontal([
        Constraint::Percentage(40),
        Constraint::Percentage(30),
        Constraint::Min(24),
    ])
    .split(area);
    let tags: Vec<String> = state
        .data
        .news
        .iter()
        .flat_map(|n| n.tags.clone())
        .collect();
    let mut counts: std::collections::BTreeMap<&str, usize> = std::collections::BTreeMap::new();
    for tag in &tags {
        *counts.entry(tag.as_str()).or_insert(0) += 1;
    }
    let mut pairs: Vec<(&str, usize)> = counts.into_iter().collect();
    pairs.sort_by_key(|a| std::cmp::Reverse(a.1));
    let t1 = panels::panel(panels::title("Trending tags", None, t), state.focused(2), t);
    crate::view::record_panel(state, 2, cols[0]);
    frame.render_widget(&t1, cols[0]);
    let lines: Vec<Line> = pairs
        .iter()
        .take(6)
        .map(|(tag, count)| {
            Line::from(vec![
                Span::styled(format!("{:<16}", tag), Style::default().fg(t.gold)),
                Span::styled(format!("{} mentions", count), Style::default().fg(t.muted)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), t1.inner(cols[0]));

    let t2 = panels::panel(panels::title("Movers tag", None, t), false, t);
    crate::view::record_panel(state, 2, cols[1]);
    frame.render_widget(&t2, cols[1]);
    let lines: Vec<Line> = state
        .data
        .instruments
        .iter()
        .filter(|q| q.change_pct.abs() > 3.0)
        .take(6)
        .map(|q| {
            Line::from(vec![
                Span::styled(format!("{:12}", q.symbol), Style::default().fg(t.text)),
                Span::styled(
                    pct(q.change_pct),
                    Style::default().fg(t.change_color(q.change_pct)),
                ),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), t2.inner(cols[1]));

    let ai_error = state
        .data
        .ai_summary
        .as_deref()
        .is_some_and(|s| s.starts_with("AI error:"));
    let badge = if ai_error {
        ("AI ERROR", t.down)
    } else if state.data.ai_summary.is_some() {
        ("AI-GENERATED", t.warning)
    } else if state.ai_enabled {
        ("enabled · run :ai", t.teal)
    } else {
        ("feature flag OFF", t.muted)
    };
    let t3 = panels::panel(panels::title("AI summary", Some(badge), t), false, t);
    crate::view::record_panel(state, 2, cols[2]);
    frame.render_widget(&t3, cols[2]);
    let inner = t3.inner(cols[2]);
    let lines: Vec<Line> = match &state.data.ai_summary {
        Some(summary) if summary.starts_with("AI error:") => vec![Line::from(Span::styled(
            crate::view::truncate(summary, inner.width.saturating_sub(2) as usize),
            Style::default().fg(t.down),
        ))],
        Some(summary) => {
            let mut lines = vec![Line::from(Span::styled(
                "AI-generated — verify against sources.",
                Style::default().fg(t.warning),
            ))];
            lines.extend(
                summary
                    .lines()
                    .take(inner.height.saturating_sub(1) as usize)
                    .map(|l| {
                        Line::from(Span::styled(
                            crate::view::truncate(l, inner.width.saturating_sub(2) as usize),
                            Style::default().fg(t.text),
                        ))
                    }),
            );
            lines
        }
        None => vec![
            Line::from(Span::styled(
                "Opt in with --features ai --ai.",
                Style::default().fg(t.muted),
            )),
            Line::from(Span::styled(
                "Set OPENAI_API_KEY, then run :ai.",
                Style::default().fg(t.muted),
            )),
            Line::from(Span::styled(
                "Headlines only; no notes or holdings are sent.",
                Style::default().fg(t.warning),
            )),
        ],
    };
    frame.render_widget(Paragraph::new(lines), inner);
}
