use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_ui::panels;

use crate::{model::AppState, view::truncate};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let cols = Layout::horizontal([
        Constraint::Percentage(36),
        Constraint::Percentage(36),
        Constraint::Min(24),
    ])
    .split(area);
    render_calendar(frame, cols[0], state);
    render_brief(frame, cols[1], state);
    render_notes(frame, cols[2], state);
}

fn render_calendar(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let derived = state.data.calendar.is_empty();
    let block = panels::panel(
        panels::title(
            if derived {
                "Latest tape"
            } else {
                "Event calendar"
            },
            Some((
                if derived {
                    "from headlines"
                } else {
                    "next 7 days"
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
    if derived {
        let lines: Vec<Line> = state
            .data
            .news
            .iter()
            .take(inner.height as usize)
            .map(|n| {
                Line::from(vec![
                    Span::styled(
                        format!("{:<12}", truncate(&n.time, 11)),
                        Style::default().fg(t.muted),
                    ),
                    Span::styled(truncate(&n.source, 10), Style::default().fg(t.teal)),
                    Span::styled(
                        truncate(&n.headline, inner.width.saturating_sub(26) as usize),
                        Style::default().fg(t.text),
                    ),
                ])
            })
            .collect();
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }
    let lines: Vec<Line> = state
        .data
        .calendar
        .iter()
        .take(inner.height as usize)
        .enumerate()
        .map(|(i, e)| {
            let sel = i == state.calendar_index;
            let base = if sel {
                Style::default().bg(t.panel)
            } else {
                Style::default()
            };
            Line::from(vec![
                Span::styled(format!("{} ", &e.date[5..]), base.fg(t.muted)),
                Span::styled(format!("{:<8}", e.kind), base.fg(t.teal)),
                Span::styled(
                    truncate(&e.title, inner.width.saturating_sub(18) as usize),
                    base.fg(t.text),
                ),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_brief(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Morning brief", Some(("auto-generated", t.gold)), t),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let brief = shapla_core::brief::generate(&state.data, state.number_mode);
    let mut lines: Vec<Line> = Vec::new();
    if let Some(next) = &state.data.next_session {
        lines.push(Line::from(Span::styled(
            format!(
                "NEXT SESSION {}  pre {} · open {} · close {} · post {}",
                next.date, next.pre_opening, next.opening, next.closing, next.post_closing
            ),
            Style::default().fg(t.teal).add_modifier(Modifier::BOLD),
        )));
    }
    if let Some(prev) = &state.data.prev_session {
        let turnover = state
            .data
            .indices
            .first()
            .map(|i| i.turnover)
            .unwrap_or(0.0);
        let delta = if prev.turnover > 0.0 && turnover > 0.0 {
            format!("{:+.1}%", (turnover / prev.turnover - 1.0) * 100.0)
        } else {
            "n/a".into()
        };
        lines.push(Line::from(Span::styled(
            format!(
                "PREV {}  turnover {} BDT · {} trades · {}/{} A/D · vs today {}",
                prev.date,
                shapla_core::format::compact_f(prev.turnover),
                prev.trades,
                prev.advanced,
                prev.declined,
                delta
            ),
            Style::default().fg(t.muted),
        )));
    }
    let more: Vec<Line> = brief
        .lines()
        .take(inner.height as usize)
        .map(|line| {
            if line.starts_with("## ") {
                Line::from(Span::styled(
                    line.trim_start_matches("## ").to_ascii_uppercase(),
                    Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
                ))
            } else if line.starts_with("# ") {
                Line::from(Span::styled(
                    line.trim_start_matches("# "),
                    Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
                ))
            } else if line.starts_with("_") || line.trim().is_empty() {
                Line::from(Span::styled(
                    truncate(line, inner.width.saturating_sub(2) as usize),
                    Style::default().fg(t.muted),
                ))
            } else {
                Line::from(Span::styled(
                    truncate(line, inner.width.saturating_sub(2) as usize),
                    Style::default().fg(if line.contains("risk") || line.contains("verify") {
                        t.warning
                    } else {
                        t.text
                    }),
                ))
            }
        })
        .collect();
    lines.extend(more);
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_notes(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Notes", Some(("Ctrl+N", t.muted)), t),
        state.focused(2),
        t,
    );
    crate::view::record_panel(state, 2, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let lines: Vec<Line> = state
        .notes
        .iter()
        .flat_map(|n| {
            let mut v = vec![Line::from(vec![Span::styled(
                format!("◆ {}", n.key),
                Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
            )])];
            v.extend(n.body.lines().skip(1).take(8).map(|l| {
                Line::from(Span::styled(
                    truncate(l, inner.width.saturating_sub(2) as usize),
                    Style::default().fg(t.muted),
                ))
            }));
            v
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}
