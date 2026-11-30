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
    let cols = Layout::horizontal([Constraint::Length(30), Constraint::Min(40)]).split(area);
    render_filters(frame, cols[0], state);
    render_results(frame, cols[1], state);
}

fn render_filters(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Filters", Some(("s sort · f filter", t.muted)), t),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let f = &state.screener;
    let lines = vec![
        Line::from(vec![
            Span::styled("Sector      ", Style::default().fg(t.muted)),
            Span::styled(&f.sector, Style::default().fg(t.gold)),
        ]),
        Line::from(vec![
            Span::styled("Category    ", Style::default().fg(t.muted)),
            Span::styled(&f.category, Style::default().fg(t.gold)),
        ]),
        Line::from(vec![
            Span::styled("P/E min/max ", Style::default().fg(t.muted)),
            Span::styled(
                format!("{:.0} – {:.0}", f.min_pe, f.max_pe),
                Style::default().fg(t.text),
            ),
        ]),
        Line::from(vec![
            Span::styled("Yield min   ", Style::default().fg(t.muted)),
            Span::styled(format!("{:.1}%", f.min_yield), Style::default().fg(t.text)),
        ]),
        Line::from(vec![
            Span::styled("Sort        ", Style::default().fg(t.muted)),
            Span::styled(
                format!(
                    "col {} {}",
                    f.sort_col + 1,
                    if f.sort_asc { "↑" } else { "↓" }
                ),
                Style::default().fg(t.text),
            ),
        ]),
        Line::from(Span::styled("n/a", Style::default().fg(t.border))),
        Line::from(Span::styled(
            "j/k  move cursor",
            Style::default().fg(t.muted),
        )),
        Line::from(Span::styled(
            "s    toggle sort",
            Style::default().fg(t.muted),
        )),
        Line::from(Span::styled(
            "Enter open stock",
            Style::default().fg(t.muted),
        )),
    ];
    let inner = block.inner(area);
    frame.render_widget(Paragraph::new(lines), inner);
    // Real 10-day market turnover history from the DSE snapshot, plus breadth.
    let chart_top = inner.y + 12;
    if chart_top + 3 < inner.bottom() && !state.data.turnover_history.is_empty() {
        let chart = Rect {
            x: inner.x,
            y: chart_top + 1,
            width: inner.width,
            height: inner.bottom().saturating_sub(chart_top + 3),
        };
        draw::braille_line(
            frame.buffer_mut(),
            chart,
            &state.data.turnover_history,
            t.teal,
            t.muted,
        );
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "10d turnover · real",
                    Style::default().fg(t.gold),
                )),
                Line::from(Span::styled(
                    format!(" {}", sparkline(&state.data.turnover_history, 16)),
                    Style::default().fg(t.teal),
                )),
            ]),
            Rect {
                x: inner.x,
                y: chart_top,
                width: inner.width,
                height: 2,
            },
        );
    }
    if let Some(b) = state.data.breadth {
        let y = inner.bottom().saturating_sub(1);
        let total = (b.advanced + b.declined).max(1) as f64;
        let label = Line::from(vec![
            Span::styled(
                format!("A/D {}/{}", b.advanced, b.declined),
                Style::default().fg(t.muted),
            ),
            Span::styled(
                format!(" {:>4.0}%", b.advanced as f64 / total * 100.0),
                Style::default().fg(t.up),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(label),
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
                y: y.saturating_sub(1),
                width: inner.width,
                height: 1,
            },
            b.advanced as f64 / total,
            t.up,
            t.down,
        );
    }
}

fn render_results(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let count = if state.data.instruments.is_empty() {
        state.data.news.len()
    } else {
        state
            .data
            .instruments
            .iter()
            .filter(|q| filter_match(q, state))
            .count()
    };
    let block = panels::panel(
        panels::title("Results", Some((&format!("{} matches", count), t.teal)), t),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    if state.data.instruments.is_empty() {
        // No price feed: show a real headline-signal table instead of blanks.
        let mut ranked = state.data.news.clone();
        ranked.sort_by(|a, b| {
            b.sentiment
                .abs()
                .partial_cmp(&a.sentiment.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let mut lines = vec![Line::from(vec![
            Span::styled(
                format!("{:<14}", "SOURCE"),
                Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
            ),
            Span::styled(format!("{:>7}", "TONE"), Style::default().fg(t.gold)),
            Span::styled(format!("{:>6}", "SCORE"), Style::default().fg(t.gold)),
            Span::styled("  HEADLINE", Style::default().fg(t.gold)),
        ])];
        for n in ranked.iter().take(inner.height.saturating_sub(1) as usize) {
            let glyph = if n.sentiment > 0.2 {
                "▲ POS"
            } else if n.sentiment < -0.2 {
                "▼ NEG"
            } else {
                "─ NEU"
            };
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{:<14}", crate::view::truncate(&n.source, 13)),
                    Style::default().fg(t.muted),
                ),
                Span::styled(
                    format!("{:>7}", glyph),
                    Style::default().fg(t.change_color(n.sentiment)),
                ),
                Span::styled(format!("{:>6.2}", n.sentiment), Style::default().fg(t.gold)),
                Span::styled(
                    format!(
                        "  {}",
                        crate::view::truncate(&n.headline, inner.width.saturating_sub(34) as usize)
                    ),
                    Style::default().fg(t.text),
                ),
            ]));
        }
        if lines.len() == 1 {
            lines.push(Line::from(Span::styled(
                "No headline feed available",
                Style::default().fg(t.muted),
            )));
        }
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }
    let mut rows: Vec<_> = state
        .data
        .instruments
        .iter()
        .filter(|q| filter_match(q, state))
        .cloned()
        .collect();
    rows.sort_by(|a, b| {
        let ord = match state.screener.sort_col {
            0 => a.symbol.cmp(&b.symbol),
            1 => b
                .change_pct
                .partial_cmp(&a.change_pct)
                .unwrap_or(std::cmp::Ordering::Equal),
            2 => b
                .turnover
                .partial_cmp(&a.turnover)
                .unwrap_or(std::cmp::Ordering::Equal),
            3 => {
                b.pe.unwrap_or(0.0)
                    .partial_cmp(&a.pe.unwrap_or(0.0))
                    .unwrap_or(std::cmp::Ordering::Equal)
            }
            _ => b
                .yield_pct
                .unwrap_or(0.0)
                .partial_cmp(&a.yield_pct.unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal),
        };
        if state.screener.sort_asc {
            ord.reverse()
        } else {
            ord
        }
    });
    // Responsive columns: full detail on wide terminals, compact on narrow ones.
    let wide = inner.width >= 100;
    let sector_w = if wide {
        inner.width.saturating_sub(88).max(10) as usize
    } else {
        12usize
    };
    let mut header = vec![
        Span::styled(
            format!("{:<14}", "TICKER"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{:>9}", "PRICE"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{:>9}", "CHG%"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("{:>11}", "TURNOVER"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
    ];
    if wide {
        header.extend([
            Span::styled(
                format!("{:>10}", "VOLUME"),
                Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:>7}", "P/E"),
                Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:>7}", "YIELD"),
                Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{:>10}", "DAY RANGE"),
                Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {:<width$}", "SECTOR", width = sector_w),
                Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
            ),
        ]);
    }
    let mut lines = vec![Line::from(header)];
    for (i, q) in rows
        .iter()
        .take(inner.height.saturating_sub(1) as usize)
        .enumerate()
    {
        let selected = i == state.instrument_index.min(rows.len().saturating_sub(1));
        let style = if selected {
            Style::default().bg(t.panel).fg(t.text)
        } else {
            Style::default().fg(t.text)
        };
        let mut spans = vec![
            Span::styled(format!("{:<14}", q.symbol), style.fg(t.gold)),
            Span::styled(format!("{:>9.2}", q.price), style),
            Span::styled(
                format!("{:>9}", pct(q.change_pct)),
                style.fg(if q.change_pct.abs() >= 3.0 {
                    t.change_color(q.change_pct)
                } else {
                    t.muted
                }),
            ),
            Span::styled(
                format!("{:>11}", shapla_core::format::compact_f(q.turnover)),
                style.fg(t.muted),
            ),
        ];
        if wide {
            spans.extend([
                Span::styled(
                    format!("{:>10}", shapla_core::format::compact_f(q.volume)),
                    style.fg(t.muted),
                ),
                Span::styled(
                    format!(
                        "{:>7}",
                        q.pe.map(|v| format!("{:.1}", v))
                            .unwrap_or_else(|| "N/A".into())
                    ),
                    style,
                ),
                Span::styled(
                    format!(
                        "{:>7}",
                        q.yield_pct
                            .map(|v| format!("{:.1}", v))
                            .unwrap_or_else(|| "N/A".into())
                    ),
                    style,
                ),
                Span::styled(
                    format!("{:>10}", day_range(q.price, q.week52_low, q.week52_high)),
                    style.fg(t.teal),
                ),
                Span::styled(
                    format!(
                        " {:<width$}",
                        crate::view::truncate(&q.sector, sector_w),
                        width = sector_w
                    ),
                    style.fg(t.muted),
                ),
            ]);
        }
        lines.push(Line::from(spans));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

/// Inline day-range marker: position of last price between session low/high.
fn day_range(price: f64, low: f64, high: f64) -> String {
    const BARS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    if !price.is_finite() || !low.is_finite() || !high.is_finite() || high <= low {
        return "n/a".into();
    }
    let pos = ((price - low) / (high - low)).clamp(0.0, 1.0);
    let bar = BARS[(pos * 7.0).round() as usize];
    format!("{} {:>3.0}%", bar, pos * 100.0)
}

fn filter_match(q: &shapla_core::Quote, state: &AppState) -> bool {
    let f = &state.screener;
    (f.sector == "All" || q.sector == f.sector)
        && (f.category == "All" || q.category == f.category)
        && q.pe.unwrap_or(0.0) >= f.min_pe
        && q.pe.unwrap_or(0.0) <= f.max_pe
        && q.yield_pct.unwrap_or(0.0) >= f.min_yield
}
