use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_core::HealthStatus;
use shapla_ui::panels;

use crate::{model::AppState, view::truncate};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let rows = Layout::vertical([Constraint::Min(10), Constraint::Length(7)]).split(area);
    let active = state
        .data
        .health
        .iter()
        .filter(|h| matches!(h.status, HealthStatus::Ok))
        .count();
    let failed = state
        .data
        .health
        .iter()
        .filter(|h| matches!(h.status, HealthStatus::Failed))
        .count();
    let block = panels::panel(
        panels::title(
            "Sources & health",
            Some((&format!("{} live · {} unavailable", active, failed), t.teal)),
            t,
        ),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, rows[0]);
    frame.render_widget(&block, rows[0]);
    let inner = block.inner(rows[0]);

    let mut lines = vec![Line::from(vec![
        Span::styled(
            format!("{:<20}", "SOURCE"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ", Style::default()),
        Span::styled(
            format!("{:<24}", "DOMAIN"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ", Style::default()),
        Span::styled(
            format!("{:<9}", "STATUS"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ", Style::default()),
        Span::styled(
            format!("{:>6}", "LATENCY"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled("  ", Style::default()),
        Span::styled(
            format!("{:>6}", "ERRORS"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "   NOTE",
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
    ])];

    for h in &state.data.health {
        let (label, color) = match h.status {
            HealthStatus::Ok => ("● OK", t.up),
            HealthStatus::Stale => ("● STALE", t.warning),
            HealthStatus::Failed => ("● UNAVAILABLE", t.down),
        };
        let note_width = inner.width.saturating_sub(74) as usize;
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<20}", truncate(&h.name, 19)),
                Style::default().fg(t.text),
            ),
            Span::styled("  ", Style::default()),
            Span::styled(
                format!("{:<24}", truncate(&h.domain, 23)),
                Style::default().fg(t.muted),
            ),
            Span::styled("  ", Style::default()),
            Span::styled(format!("{:<9}", label), Style::default().fg(color)),
            Span::styled("  ", Style::default()),
            Span::styled(
                format!("{:>5}ms", h.latency_ms),
                Style::default().fg(t.muted),
            ),
            Span::styled("  ", Style::default()),
            Span::styled(
                format!("{:>6}", h.errors),
                Style::default().fg(if h.errors > 0 { t.down } else { t.muted }),
            ),
            Span::styled(
                format!("   {}", truncate(&h.note, note_width)),
                Style::default().fg(t.muted),
            ),
        ]));
    }
    if state.data.health.is_empty() {
        lines.push(Line::from(Span::styled(
            "No providers active — run without --offline",
            Style::default().fg(t.muted),
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);

    let note = panels::panel(
        panels::title("Data integrity", None, t),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, rows[1]);
    frame.render_widget(&note, rows[1]);
    let regime = shapla_core::backtest::latest_regime();
    let issues = shapla_data::quality::check_quotes(&state.data.instruments, regime);
    let quality_line = if issues.is_empty() {
        format!(
            "Quality checks: {} quotes clean · tiered circuit from verified regimes.yaml",
            state.data.instruments.len()
        )
    } else {
        let first = issues
            .first()
            .map(|i| format!("{:?} {}", i.kind, i.symbol))
            .unwrap_or_default();
        format!(
            "Quality checks: {} issues (first: {}) — discard affected data",
            issues.len(),
            first
        )
    };
    let quality_color = if issues.is_empty() { t.teal } else { t.warning };
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled("Active providers: DSE snapshot, Bangladesh Bank, RSS headlines, World Bank, embedded GEO boundaries.", Style::default().fg(t.text))),
            Line::from(Span::styled("DSE data is delayed and unofficial; its robots.txt disallows /api. Verify terms before relying on it.", Style::default().fg(t.warning))),
            Line::from(Span::styled("Freshness dot: green live · amber stale · red unavailable. Every panel shows its source badge.", Style::default().fg(t.text))),
            Line::from(Span::styled(
                format!("Consumed: {} indices · {} prices · {} movers · {} rates · {} macro series · {} headlines",
                    state.data.indices.len(), state.data.instruments.len(), state.data.movers.len(),
                    state.data.rates.len(), state.data.macro_series.len(), state.data.news.len()),
                Style::default().fg(t.teal))),
            Line::from(Span::styled(quality_line, Style::default().fg(quality_color))),
            Line::from(Span::styled("Not in public feeds: L2 depth, EPS/NAV, dividends, official district stats — use --licensed.", Style::default().fg(t.warning))),
            Line::from(Span::styled("Research tooling only — not investment advice.", Style::default().fg(t.gold).add_modifier(Modifier::BOLD))),
        ]),
        note.inner(rows[1]),
    );
}
