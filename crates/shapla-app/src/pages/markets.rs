use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, LineGauge, Paragraph},
    Frame,
};
use shapla_core::format;
use shapla_ui::{draw, panels};

use crate::{model::AppState, pages::pct, view::truncate};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let rows = Layout::vertical([
        Constraint::Length(2),
        Constraint::Min(12),
        Constraint::Length(13),
    ])
    .split(area);

    let mut spans = vec![Span::styled(
        "  MARKETS  ",
        Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
    )];
    if state.data.indices.is_empty() {
        spans.push(Span::styled(
            "  price feed unavailable — derived views below  ",
            Style::default().fg(t.muted),
        ));
    }
    for idx in &state.data.indices {
        spans.push(Span::styled(
            format!(
                "{} {}  ",
                idx.symbol,
                format::decimal(idx.value, 2, state.number_mode)
            ),
            Style::default().fg(t.text),
        ));
        spans.push(Span::styled(
            format!("{}   ", pct(idx.change_pct)),
            Style::default().fg(t.change_color(idx.change_pct)),
        ));
    }
    frame.render_widget(
        Paragraph::new(Line::from(spans)).style(Style::default().bg(t.panel)),
        rows[0],
    );

    let mid = Layout::horizontal([Constraint::Percentage(62), Constraint::Min(30)]).split(rows[1]);
    let bot = Layout::horizontal([
        Constraint::Percentage(36),
        Constraint::Percentage(34),
        Constraint::Min(24),
    ])
    .split(rows[2]);

    render_index_chart(frame, mid[0], state);
    render_breadth(frame, mid[1], state);
    render_heatmap(frame, bot[0], state);
    render_active(frame, bot[1], state);
    render_movers(frame, bot[2], state);
}

fn render_index_chart(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let real = !state.data.indices.is_empty();
    let block = panels::panel(
        panels::title(
            if real {
                "DSEX index"
            } else {
                "Macro pulse · GDP growth"
            },
            Some((
                if real {
                    state.timeframe.label()
                } else {
                    "World Bank"
                },
                t.gold,
            )),
            t,
        ),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let (points, color) = if let Some(idx) = state.data.indices.first() {
        let n = state.timeframe.index_points(state.zoom);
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
            t.teal,
        )
    } else if let Some(s) = state.data.macro_series.first() {
        (s.values.clone(), t.gold)
    } else {
        (Vec::new(), t.muted)
    };
    if points.len() > 1 {
        draw::line_chart(frame.buffer_mut(), inner, &points, color, t.muted);
    } else {
        frame.render_widget(Paragraph::new("No index or macro feed available"), inner);
    }
}

fn render_breadth(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title(
            "Breadth & risk",
            Some((
                if state.data.breadth.is_some() {
                    "exchange"
                } else {
                    "price feed required"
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
    let (advances, declines, traded) = match state.data.breadth {
        Some(b) => (b.advanced as usize, b.declined as usize, b.traded as usize),
        None => (
            state
                .data
                .instruments
                .iter()
                .filter(|q| q.change_pct > 0.0)
                .count(),
            state
                .data
                .instruments
                .iter()
                .filter(|q| q.change_pct < 0.0)
                .count(),
            state.data.instruments.len(),
        ),
    };
    let total = advances + declines;
    let ratio = if total == 0 {
        0.5
    } else {
        advances as f64 / total as f64
    };
    let gauge = LineGauge::default()
        .block(Block::default())
        .filled_style(Style::default().fg(t.up))
        .unfilled_style(Style::default().fg(t.down))
        .label(Line::from(format!(
            "A/D  {}/{} · {} traded",
            advances, declines, traded
        )))
        .ratio(ratio);
    frame.render_widget(
        gauge,
        Rect {
            x: inner.x,
            y: inner.y,
            width: inner.width,
            height: 1,
        },
    );
    let turnover = state
        .data
        .indices
        .first()
        .map(|i| i.turnover)
        .unwrap_or(0.0);
    let mut lines = vec![Line::from(vec![
        Span::styled("Turnover   ", Style::default().fg(t.muted)),
        Span::styled(
            if turnover > 0.0 {
                format::crore(turnover, state.number_mode)
            } else {
                "requires price feed".into()
            },
            Style::default().fg(if turnover > 0.0 { t.gold } else { t.muted }),
        ),
    ])];
    if state.data.instruments.is_empty() {
        lines.push(Line::from(Span::styled(
            "Circuit/floor/52w watches require a price feed.",
            Style::default().fg(t.muted),
        )));
    } else {
        let highs = state
            .data
            .instruments
            .iter()
            .filter(|q| q.price >= q.week52_high * 0.99)
            .count();
        let lows = state
            .data
            .instruments
            .iter()
            .filter(|q| q.price <= q.week52_low * 1.01)
            .count();
        lines.push(Line::from(format!("52w highs {} · lows {}", highs, lows)));
    }
    frame.render_widget(
        Paragraph::new(lines),
        Rect {
            y: inner.y + 2,
            height: inner.height.saturating_sub(2),
            ..inner
        },
    );
}

fn render_heatmap(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let derived = state.data.sectors.is_empty();
    let block = panels::panel(
        panels::title(
            if derived {
                "Topic heat"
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
        state.focused(2),
        t,
    );
    crate::view::record_panel(state, 2, area);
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
        t.background,
        t.neutral,
    );
}

fn render_active(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title(
            if state.data.instruments.is_empty() {
                "Topic activity"
            } else {
                "Most active (value)"
            },
            Some(("derived", t.muted)),
            t,
        ),
        state.focused(3),
        t,
    );
    crate::view::record_panel(state, 3, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let lines: Vec<Line> = if state.data.instruments.is_empty() {
        let mut counts: std::collections::BTreeMap<String, usize> =
            std::collections::BTreeMap::new();
        for n in &state.data.news {
            for tag in &n.tags {
                *counts.entry(tag.clone()).or_insert(0) += 1;
            }
        }
        let mut rows: Vec<_> = counts.into_iter().collect();
        rows.sort_by_key(|a| std::cmp::Reverse(a.1));
        rows.into_iter()
            .take(inner.height as usize)
            .map(|(tag, c)| {
                Line::from(vec![
                    Span::styled(
                        format!("{:<16}", truncate(&tag, 15)),
                        Style::default().fg(t.gold),
                    ),
                    Span::styled(format!("{:>3} mentions", c), Style::default().fg(t.text)),
                ])
            })
            .collect()
    } else {
        let mut list = state.data.instruments.clone();
        list.sort_by(|a, b| {
            b.turnover
                .partial_cmp(&a.turnover)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        list.iter()
            .take(inner.height as usize)
            .map(|q| {
                Line::from(vec![
                    Span::styled(format!("{:12}", q.symbol), Style::default().fg(t.gold)),
                    Span::styled(format!("{:>8.2}", q.price), Style::default().fg(t.text)),
                    Span::styled(
                        format!(" {:>10}", format::crore(q.turnover, state.number_mode)),
                        Style::default().fg(t.muted),
                    ),
                    Span::styled(
                        format!(" {}", pct(q.change_pct)),
                        Style::default().fg(t.change_color(q.change_pct)),
                    ),
                ])
            })
            .collect()
    };
    let mut lines = lines;
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "No activity feed available",
            Style::default().fg(t.muted),
        )));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_movers(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let derived = state.data.movers.is_empty() && state.data.instruments.is_empty();
    let block = panels::panel(
        panels::title(
            if derived { "Signal board" } else { "Movers" },
            Some((if derived { "from headlines" } else { "24h" }, t.muted)),
            t,
        ),
        state.focused(4),
        t,
    );
    crate::view::record_panel(state, 4, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut lines = Vec::new();
    if derived {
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
                    truncate(&n.headline, inner.width.saturating_sub(12) as usize),
                    Style::default().fg(t.text),
                ),
            ]));
        }
    } else {
        let mut list = state.data.instruments.clone();
        list.sort_by(|a, b| {
            b.change_pct
                .abs()
                .partial_cmp(&a.change_pct.abs())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for q in list.iter().take(inner.height as usize) {
            lines.push(Line::from(vec![
                Span::styled(
                    pct(q.change_pct),
                    Style::default().fg(t.change_color(q.change_pct)),
                ),
                Span::styled(
                    format!(" {:12}", q.symbol),
                    Style::default().fg(t.text).add_modifier(Modifier::BOLD),
                ),
                Span::styled(format!(" {:>7.2}", q.price), Style::default().fg(t.text)),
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
