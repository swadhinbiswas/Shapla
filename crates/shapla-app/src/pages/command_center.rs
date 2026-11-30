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
    pages::{pct, sparkline},
};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let rows = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(10),
        Constraint::Length(12),
    ])
    .split(area);

    // Ticker strip.
    let mut spans = vec![Span::styled("  INDICES  ", Style::default().fg(t.muted))];
    for idx in state.data.indices.iter().take(5) {
        spans.push(Span::styled(
            format!("{} ", idx.symbol),
            Style::default().fg(t.text).add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(
            format!(
                "{} ",
                shapla_core::format::decimal(idx.value, 2, state.number_mode)
            ),
            Style::default().fg(t.text),
        ));
        spans.push(Span::styled(
            format!("{}   ", pct(idx.change_pct)),
            Style::default().fg(t.change_color(idx.change_pct)),
        ));
    }
    for rate in state.data.rates.iter().take(3) {
        spans.push(Span::styled(
            format!("{} ", rate.name),
            Style::default().fg(t.muted),
        ));
        spans.push(Span::styled(
            format!("{:>7.2}   ", rate.value),
            Style::default().fg(t.gold),
        ));
    }
    let erp = match (state.data.earnings_yield, state.data.tbill_364d) {
        (Some(ey), Some(tb)) => shapla_core::analytics::erp_spread(ey, tb),
        _ => None,
    };
    let call_money = state
        .data
        .rates
        .iter()
        .find(|r| r.name == "Call money")
        .map(|r| r.value);
    let breadth_ratio = state.data.breadth.map(|b| {
        let total = b.advanced + b.declined;
        if total == 0 {
            0.5
        } else {
            b.advanced as f64 / total as f64
        }
    });
    let regime = shapla_core::analytics::classify_regime(erp, call_money, breadth_ratio);
    match (erp, regime) {
        (Some(spread), Some(regime)) => {
            spans.push(Span::styled(
                format!(" ERP {:+.2}% ", spread),
                Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
            ));
            spans.push(Span::styled(
                format!(" {} ", regime.label()),
                Style::default().fg(t.teal),
            ));
        }
        _ => spans.push(Span::styled(
            "  ERP: requires yield feed  ",
            Style::default().fg(t.muted),
        )),
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.panel).fg(t.text)),
        rows[0],
    );

    let mid = Layout::horizontal([
        Constraint::Percentage(34),
        Constraint::Percentage(33),
        Constraint::Min(24),
    ])
    .split(rows[1]);
    let bottom = Layout::horizontal([
        Constraint::Percentage(30),
        Constraint::Percentage(40),
        Constraint::Min(24),
    ])
    .split(rows[2]);

    render_chart(frame, mid[0], state);
    render_heatmap(frame, mid[1], state);
    render_movers(frame, mid[2], state);
    render_rates(frame, bottom[0], state);
    render_news(frame, bottom[1], state);
    render_calendar(frame, bottom[2], state);
}

fn render_chart(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let has_intraday = state
        .data
        .indices
        .first()
        .is_some_and(|i| !i.history.is_empty());
    let (title, badge, color) = if !state.data.indices.is_empty() {
        let b = if has_intraday {
            format!(
                "1D · {}",
                state.data.session_date.as_deref().unwrap_or("session")
            )
        } else {
            "10d turnover proxy".to_string()
        };
        ("DSEX · intraday", b, t.teal)
    } else {
        ("Macro pulse · GDP growth", "World Bank".to_string(), t.gold)
    };
    let block = panels::panel(
        panels::title(title, Some((&badge, t.gold)), t),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);

    let n = state.timeframe.index_points(state.zoom);
    let (points, label, change) = if let Some(idx) = state.data.indices.first() {
        let history = if idx.history.is_empty() {
            &state.data.turnover_history
        } else {
            &idx.history
        };
        (
            history
                .iter()
                .rev()
                .take(n)
                .rev()
                .copied()
                .collect::<Vec<_>>(),
            format!(
                "{}  {}",
                shapla_core::format::decimal(idx.value, 2, state.number_mode),
                pct(idx.change_pct)
            ),
            idx.change_pct,
        )
    } else if let Some(series) = state
        .data
        .macro_series
        .iter()
        .find(|s| s.name == "GDP growth")
    {
        let last = series.values.last().copied().unwrap_or(0.0);
        let prev = series.values.iter().rev().nth(1).copied().unwrap_or(last);
        (
            series
                .values
                .iter()
                .rev()
                .take(n)
                .rev()
                .copied()
                .collect::<Vec<_>>(),
            format!(
                "{:.2}%  {}",
                last,
                pct(if prev == 0.0 {
                    0.0
                } else {
                    (last - prev) / prev * 100.0
                })
            ),
            last - prev,
        )
    } else {
        (
            Vec::new(),
            "No index or macro feed available".to_string(),
            0.0,
        )
    };
    if points.len() > 1 {
        draw::line_chart(frame.buffer_mut(), inner, &points, color, t.muted);
        let hi = points.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let lo = points.iter().copied().fold(f64::INFINITY, f64::min);
        let label = format!("{}   H {:.2}  L {:.2}", label, hi, lo);
        frame.render_widget(
            Paragraph::new(Line::from(Span::styled(
                label,
                Style::default().fg(t.muted),
            ))),
            Rect {
                x: inner.x + 1,
                y: inner.bottom().saturating_sub(2),
                width: inner.width.saturating_sub(2),
                height: 1,
            },
        );
    }
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            label,
            Style::default()
                .fg(t.change_color(change))
                .add_modifier(Modifier::BOLD),
        ))),
        Rect {
            x: inner.x + 1,
            y: inner.y,
            width: inner.width.saturating_sub(2),
            height: 1,
        },
    );
}

fn render_heatmap(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let derived = state.data.sectors.is_empty();
    let block = panels::panel(
        panels::title(
            if derived {
                "Topic heatmap"
            } else {
                "Sector heatmap"
            },
            Some((
                if derived {
                    "from headlines"
                } else {
                    "turnover"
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
    let items: Vec<(String, f64, f64)> = if derived {
        crate::pages::topic_mentions(&state.data.news, 8)
    } else {
        {
            let mut sorted = state.data.sectors.clone();
            sorted.sort_by(|a, b| {
                b.turnover
                    .partial_cmp(&a.turnover)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let max = sorted.first().map(|s| s.turnover.max(1.0)).unwrap_or(1.0);
            let mut top: Vec<_> = sorted
                .iter()
                .take(8)
                .map(|s| (s.name.clone(), s.change_pct, s.turnover / max))
                .collect();
            if sorted.len() > 8 {
                let rest: Vec<&_> = sorted.iter().skip(8).collect();
                let value = rest.iter().map(|s| s.turnover * s.change_pct).sum::<f64>()
                    / rest.iter().map(|s| s.turnover).sum::<f64>().max(1.0);
                top.push((
                    "Other".into(),
                    value,
                    (rest.iter().map(|s| s.turnover).sum::<f64>() / max),
                ));
            }
            top
        }
    };
    if items.is_empty() {
        frame.render_widget(Paragraph::new("No sector or headline data"), inner);
        return;
    }
    draw::treemap(
        frame.buffer_mut(),
        inner,
        &items,
        t.up,
        t.down,
        t.text,
        t.gold,
    );
}

fn render_movers(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let derived = state.data.movers.is_empty() && state.data.instruments.is_empty();
    let block = panels::panel(
        panels::title(
            if derived {
                "Signal board"
            } else {
                "Top movers"
            },
            Some((if derived { "from headlines" } else { "DSE" }, t.muted)),
            t,
        ),
        state.focused(2),
        t,
    );
    crate::view::record_panel(state, 2, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut lines = Vec::new();
    if !state.data.movers.is_empty() {
        for m in state.data.movers.iter().take(inner.height as usize) {
            lines.push(Line::from(vec![
                Span::styled(
                    pct(m.change_pct),
                    Style::default().fg(t.change_color(m.change_pct)),
                ),
                Span::styled(
                    format!(" {:12}", m.symbol),
                    Style::default().fg(t.text).add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" {:>8.2}", m.price), Style::default().fg(t.text)),
            ]));
        }
    } else {
        for q in state
            .data
            .instruments
            .iter()
            .filter(|q| q.change_pct.abs() > 4.0)
            .take(inner.height as usize)
        {
            lines.push(Line::from(vec![
                Span::styled(
                    pct(q.change_pct),
                    Style::default().fg(t.change_color(q.change_pct)),
                ),
                Span::styled(
                    format!(" {:12}", q.symbol),
                    Style::default().fg(t.text).add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" {:>8.2}", q.price), Style::default().fg(t.text)),
            ]));
        }
    }
    if lines.is_empty() && derived {
        let mut ranked = state.data.news.clone();
        ranked.sort_by(|a, b| {
            b.sentiment
                .abs()
                .partial_cmp(&a.sentiment.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for n in ranked.iter().take(inner.height as usize) {
            let glyph = if n.sentiment > 0.0 {
                "▲"
            } else if n.sentiment < 0.0 {
                "▼"
            } else {
                "─"
            };
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{} {:+.2} ", glyph, n.sentiment),
                    Style::default().fg(t.change_color(n.sentiment)),
                ),
                Span::styled(
                    crate::view::truncate(&n.headline, inner.width.saturating_sub(12) as usize),
                    Style::default().fg(t.text),
                ),
            ]));
        }
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "No mover feed available",
            Style::default().fg(t.muted),
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_rates(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let derived = state.data.rates.is_empty();
    let block = panels::panel(
        panels::title(
            if derived { "Macro pulse" } else { "Rates & FX" },
            Some((if derived { "World Bank" } else { "BB" }, t.muted)),
            t,
        ),
        state.focused(3),
        t,
    );
    crate::view::record_panel(state, 3, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let lines: Vec<Line> = if derived {
        state
            .data
            .macro_series
            .iter()
            .take(5)
            .map(|s| {
                let last = s.values.last().copied().unwrap_or(0.0);
                Line::from(vec![
                    Span::styled(
                        format!("{:<14}", crate::view::truncate(&s.name, 13)),
                        Style::default().fg(t.muted),
                    ),
                    Span::styled(format!("{:>8.2}", last), Style::default().fg(t.text)),
                    Span::styled(
                        format!(" {}", sparkline(&s.values, 8)),
                        Style::default().fg(t.teal),
                    ),
                ])
            })
            .collect()
    } else {
        let shown: Vec<_> = state.data.rates.iter().take(5).collect();
        let max = shown
            .iter()
            .map(|r| r.value.abs())
            .fold(0.0f64, f64::max)
            .max(1.0);
        shown
            .iter()
            .map(|r| {
                let n = ((r.value.abs() / max) * 8.0).round().max(1.0) as usize;
                let bar: String = "▮".repeat(n.min(8));
                Line::from(vec![
                    Span::styled(format!("{:<16}", r.name), Style::default().fg(t.muted)),
                    Span::styled(format!("{:>8.2}", r.value), Style::default().fg(t.text)),
                    Span::styled(format!("  {:8}", bar), Style::default().fg(t.teal)),
                ])
            })
            .collect()
    };
    let mut lines = lines;
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "No rate or macro feed available",
            Style::default().fg(t.muted),
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_news(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("News & filings", Some(("live", t.up)), t),
        state.focused(4),
        t,
    );
    crate::view::record_panel(state, 4, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let lines: Vec<Line> = state
        .data
        .news
        .iter()
        .take(8)
        .map(|n| {
            let raw = n
                .time
                .split_whitespace()
                .find(|p| p.contains(':'))
                .unwrap_or(&n.time);
            let short: String = raw.chars().take(5).collect();
            let glyph = if n.sentiment > 0.2 {
                "▲"
            } else if n.sentiment < -0.2 {
                "▼"
            } else {
                "·"
            };
            Line::from(vec![
                Span::styled(format!("{:>5} ", short), Style::default().fg(t.muted)),
                Span::styled(
                    format!("{} ", glyph),
                    Style::default().fg(t.change_color(n.sentiment)),
                ),
                Span::styled(
                    crate::view::truncate(&n.headline, inner.width.saturating_sub(12) as usize),
                    Style::default().fg(t.text),
                ),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_calendar(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let derived = state.data.calendar.is_empty();
    let block = panels::panel(
        panels::title(
            if derived {
                "Latest tape"
            } else {
                "Calendar · 7d"
            },
            Some((if derived { "from headlines" } else { "events" }, t.muted)),
            t,
        ),
        state.focused(5),
        t,
    );
    crate::view::record_panel(state, 5, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut lines: Vec<Line> = if derived {
        state
            .data
            .news
            .iter()
            .take(9)
            .map(|n| {
                Line::from(vec![
                    Span::styled(
                        format!("{:<12}", crate::view::truncate(&n.time, 11)),
                        Style::default().fg(t.muted),
                    ),
                    Span::styled(
                        crate::view::truncate(&n.source, 10),
                        Style::default().fg(t.teal),
                    ),
                    Span::styled(
                        crate::view::truncate(&n.headline, inner.width.saturating_sub(26) as usize),
                        Style::default().fg(t.text),
                    ),
                ])
            })
            .collect()
    } else {
        state
            .data
            .calendar
            .iter()
            .take(9)
            .map(|e| {
                Line::from(vec![
                    Span::styled(format!("{} ", &e.date[5..]), Style::default().fg(t.muted)),
                    Span::styled(format!("{:<9}", e.kind), Style::default().fg(t.teal)),
                    Span::styled(
                        crate::view::truncate(&e.title, inner.width.saturating_sub(18) as usize),
                        Style::default().fg(t.text),
                    ),
                ])
            })
            .collect()
    };
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "No event or headline feed available",
            Style::default().fg(t.muted),
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}
