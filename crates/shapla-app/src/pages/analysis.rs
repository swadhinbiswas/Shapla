//! Signal Analysis — derived from real headlines and open macro data.
//! Everything shown here is computed, not sourced as a finished metric.

use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_core::sentiment;
use shapla_ui::{draw, panels};

use crate::{model::AppState, pages::sparkline, view::truncate};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let cols = Layout::horizontal([
        Constraint::Percentage(42),
        Constraint::Percentage(30),
        Constraint::Min(24),
    ])
    .split(area);
    let left = Layout::vertical([Constraint::Percentage(52), Constraint::Min(10)]).split(cols[0]);
    let mid = Layout::vertical([Constraint::Percentage(52), Constraint::Min(10)]).split(cols[1]);

    render_sentiment(frame, left[0], state);
    render_trend(frame, left[1], state);
    render_tags(frame, mid[0], state);
    render_macro(frame, mid[1], state);
    render_regime(frame, cols[2], state);
}

fn render_sentiment(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Headline sentiment", Some(("derived", t.teal)), t),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    if state.data.news.is_empty() {
        frame.render_widget(Paragraph::new("No headline feed available"), inner);
        return;
    }
    let mut pos = 0;
    let mut neu = 0;
    let mut neg = 0;
    for n in &state.data.news {
        match sentiment::label(n.sentiment) {
            "positive" => pos += 1,
            "negative" => neg += 1,
            _ => neu += 1,
        }
    }
    let total = (pos + neu + neg).max(1) as f64;
    let rows = [
        ("Positive", pos, t.up),
        ("Neutral", neu, t.muted),
        ("Negative", neg, t.down),
    ];
    let mut lines = Vec::new();
    for (label, count, color) in rows {
        let ratio = count as f64 / total;
        lines.push(Line::from(vec![
            Span::styled(format!("{:<9}", label), Style::default().fg(color)),
            Span::styled(format!("{:>3}  ", count), Style::default().fg(t.text)),
            Span::styled(
                format!("{:>5.1}%", ratio * 100.0),
                Style::default().fg(t.gold),
            ),
        ]));
        if inner.width > 24 {
            let bar = Rect {
                x: inner.x + 11,
                y: inner.y + lines.len() as u16,
                width: inner.width.saturating_sub(18),
                height: 1,
            };
            draw::mini_bar(frame.buffer_mut(), bar, ratio, color, t.border);
        }
    }
    let avg: f64 = state.data.news.iter().map(|n| n.sentiment).sum::<f64>() / total;
    lines.push(Line::from(Span::styled(
        format!("Net tone {:+.2} · {}", avg, sentiment::label(avg)),
        Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
    )));
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_trend(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Sentiment tape", Some(("newest → oldest", t.muted)), t),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    if state.data.news.len() < 2 {
        frame.render_widget(Paragraph::new("Need at least two headlines"), inner);
        return;
    }
    let values: Vec<f64> = state.data.news.iter().rev().map(|n| n.sentiment).collect();
    let signals = values.iter().filter(|v| v.abs() > 0.001).count();
    if signals < 3 {
        let lines = vec![
            Line::from(Span::styled(
                "Sentiment tape unavailable",
                Style::default().fg(t.warning).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!(
                    "Only {}/{} headlines carry a lexical signal",
                    signals,
                    values.len()
                ),
                Style::default().fg(t.muted),
            )),
            Line::from(Span::styled(
                "No chart is drawn rather than faking a flat series.",
                Style::default().fg(t.muted),
            )),
        ];
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }
    draw::braille_line(frame.buffer_mut(), inner, &values, t.teal, t.muted);
}

fn render_tags(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Topic heat", Some(("from tags", t.muted)), t),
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
            if tag.eq_ignore_ascii_case("LIVE") {
                continue;
            }
            let e = counts.entry(tag.clone()).or_insert((0, 0.0));
            e.0 += 1;
            e.1 += n.sentiment;
        }
    }
    let mut rows: Vec<_> = counts.into_iter().collect();
    rows.sort_by_key(|a| std::cmp::Reverse(a.1 .0));
    if rows.is_empty() {
        frame.render_widget(Paragraph::new("No tags in headline feed"), inner);
        return;
    }
    let lines: Vec<Line> = rows
        .iter()
        .take(inner.height.saturating_sub(1) as usize)
        .map(|(tag, (count, sent))| {
            let avg = *sent / *count as f64;
            Line::from(vec![
                Span::styled(
                    format!("{:<12}", truncate(tag, 11)),
                    Style::default().fg(t.text),
                ),
                Span::styled(format!("{:>3} ", count), Style::default().fg(t.muted)),
                Span::styled(
                    sentiment::label(avg),
                    Style::default().fg(t.change_color(avg)),
                ),
                Span::styled(format!(" {:>4.1}", avg), Style::default().fg(t.gold)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_macro(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Macro pulse", Some(("World Bank", t.muted)), t),
        state.focused(3),
        t,
    );
    crate::view::record_panel(state, 3, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    if state.data.macro_series.is_empty() {
        frame.render_widget(Paragraph::new("No macro series available"), inner);
        return;
    }
    let lines: Vec<Line> = state
        .data
        .macro_series
        .iter()
        .take(inner.height as usize)
        .map(|s| {
            let last = s.values.last().copied().unwrap_or(0.0);
            let spark = sparkline(&s.values, 12.min(inner.width.saturating_sub(28) as usize));
            Line::from(vec![
                Span::styled(
                    format!("{:<16}", truncate(&s.name, 15)),
                    Style::default().fg(t.text),
                ),
                Span::styled(format!("{:>7.2}", last), Style::default().fg(t.gold)),
                Span::styled(format!(" {}", spark), Style::default().fg(t.teal)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_regime(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Decision read", Some(("derived", t.gold)), t),
        state.focused(4),
        t,
    );
    crate::view::record_panel(state, 4, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let erp = match (state.data.earnings_yield, state.data.tbill_364d) {
        (Some(a), Some(b)) => shapla_core::analytics::erp_spread(a, b),
        _ => None,
    };
    let call = state
        .data
        .rates
        .iter()
        .find(|r| r.name == "Call money")
        .map(|r| r.value);
    let breadth = state.data.breadth.map(|b| {
        let n = b.advanced + b.declined;
        if n == 0 {
            0.5
        } else {
            b.advanced as f64 / n as f64
        }
    });
    let regime = shapla_core::analytics::classify_regime(erp, call, breadth);
    let mut lines = vec![
        Line::from(Span::styled(
            "MARKET REGIME",
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            regime
                .map(|r| r.label().to_string())
                .unwrap_or_else(|| "Feeds unavailable".into()),
            Style::default().fg(regime.map(|_| t.teal).unwrap_or(t.muted)),
        )),
        Line::from(Span::styled(
            format!(
                "ERP: {}",
                erp.map(|v| format!("{:+.2}%", v))
                    .unwrap_or_else(|| "needs DS30 yield".into())
            ),
            Style::default().fg(t.text),
        )),
        Line::from(Span::styled("", Style::default())),
        Line::from(Span::styled(
            "DATA AVAILABILITY",
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        )),
    ];
    if let Some(q) = state.data.quakes.first() {
        lines.push(Line::from(Span::styled(
            format!(
                "Quake M{:.1} · {} km · {}",
                q.magnitude,
                q.depth_km as u32,
                truncate(&q.place, 22)
            ),
            Style::default().fg(t.warning),
        )));
    }
    if let Some(w) = state.data.weather.first() {
        lines.push(Line::from(Span::styled(
            format!(
                "{} {:.1}°C · rain {:.1}mm",
                w.location, w.temp_c, w.precip_mm
            ),
            Style::default().fg(t.info),
        )));
    }
    if !state.data.quakes.is_empty() || !state.data.weather.is_empty() {
        lines.push(Line::from(Span::styled("", Style::default())));
    }
    for h in state.data.health.iter().take(10) {
        let color = match h.status {
            shapla_core::HealthStatus::Ok => t.up,
            shapla_core::HealthStatus::Stale => t.warning,
            shapla_core::HealthStatus::Failed => t.muted,
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<18}", truncate(&h.name, 17)),
                Style::default().fg(color),
            ),
            Span::styled(
                match h.status {
                    shapla_core::HealthStatus::Ok => "live",
                    shapla_core::HealthStatus::Stale => "stale",
                    shapla_core::HealthStatus::Failed => "no feed",
                },
                Style::default().fg(color),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}
