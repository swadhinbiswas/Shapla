use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_core::indicators;
use shapla_ui::{draw, panels};

use crate::{
    model::AppState,
    pages::{money, pct},
    update::timeframe_for_zoom,
};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let rows = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(12),
        Constraint::Length(13),
    ])
    .split(area);
    let q = state
        .data
        .instruments
        .iter()
        .find(|q| q.symbol == state.selected_stock)
        .or_else(|| state.data.instruments.first());

    if let Some(q) = q {
        let line1 = Line::from(vec![
            Span::styled(
                format!(" {}  ", q.symbol),
                Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{}  ", crate::view::truncate(&q.name, 30)),
                Style::default().fg(t.text),
            ),
            Span::styled(
                format!(" {:>8.2}  ", q.price),
                Style::default()
                    .fg(t.change_color(q.change_pct))
                    .add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{}   ", pct(q.change_pct)),
                Style::default().fg(t.change_color(q.change_pct)),
            ),
            Span::styled(
                format!(
                    "{} · {} · {}",
                    q.sector,
                    q.category,
                    money(q.market_cap, state.number_mode)
                ),
                Style::default().fg(t.muted),
            ),
        ]);
        frame.render_widget(
            Paragraph::new(line1).style(Style::default().bg(t.panel)),
            rows[0],
        );
    }

    let bottom = Layout::horizontal([
        Constraint::Percentage(30),
        Constraint::Percentage(34),
        Constraint::Min(24),
    ])
    .split(rows[2]);
    render_chart(frame, rows[1], state);
    render_fundamentals(frame, bottom[0], state);
    render_history(frame, bottom[1], state);
    render_disclosures(frame, bottom[2], state);
}

fn render_chart(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let indicators_label: Vec<&str> = ["SMA20", "EMA20", "RSI14", "MACD", "BOLL"]
        .iter()
        .enumerate()
        .filter(|(i, _)| state.show_indicators[*i])
        .map(|(_, s)| *s)
        .collect();
    let title_badge = if indicators_label.is_empty() {
        state.timeframe.label().to_string()
    } else {
        indicators_label.join(" ")
    };
    let block = panels::panel(
        panels::title(
            &format!(
                "{} · {} · {}",
                state.selected_stock,
                state.timeframe.label(),
                title_badge
            ),
            Some(("candles", t.gold)),
            t,
        ),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let n = timeframe_for_zoom(state.timeframe, state.zoom);
    let candles: Vec<_> = state
        .data
        .candles
        .iter()
        .rev()
        .take(n)
        .rev()
        .cloned()
        .collect();
    if candles.is_empty() {
        // No licensed OHLC feed: draw real headline tone instead of a blank chart.
        if state.data.news.len() > 1 {
            let values: Vec<f64> = state.data.news.iter().rev().map(|n| n.sentiment).collect();
            draw::braille_line(frame.buffer_mut(), inner, &values, t.teal, t.muted);
            frame.render_widget(
                Paragraph::new("Headline tone: candlesticks require an exchange feed")
                    .style(Style::default().fg(t.warning)),
                Rect {
                    x: inner.x + 1,
                    y: inner.y,
                    width: inner.width.saturating_sub(2),
                    height: 1,
                },
            );
        } else {
            frame.render_widget(
                Paragraph::new("No price history or headline feed available"),
                inner,
            );
        }
        return;
    }
    draw::candlestick(
        frame.buffer_mut(),
        inner,
        &candles,
        t.up,
        t.down,
        t.muted,
        true,
    );
    if state.show_indicators[0] {
        let closes: Vec<f64> = candles.iter().map(|c| c.close).collect();
        let sma = indicators::sma(&closes, 20);
        if !sma.is_empty() {
            draw::braille_line(frame.buffer_mut(), inner, &sma, t.gold, t.muted);
        }
    }
    if let Some(pos) = state.crosshair {
        let p = pos.min(candles.len().saturating_sub(1));
        if let Some(c) = candles.get(p) {
            let label = format!(
                "O {:.2}  H {:.2}  L {:.2}  C {:.2}  V {:.2}M",
                c.open,
                c.high,
                c.low,
                c.close,
                c.volume / 1e6
            );
            frame.render_widget(
                Paragraph::new(label).style(Style::default().fg(t.info)),
                Rect {
                    x: inner.x + 1,
                    y: inner.y,
                    width: inner.width.saturating_sub(2),
                    height: 1,
                },
            );
        }
    }
    if state.real_prices {
        frame.render_widget(
            Paragraph::new("Candle history is indicative; LTP and day range are live.")
                .style(Style::default().fg(t.warning)),
            Rect {
                x: inner.x + 1,
                y: inner.bottom().saturating_sub(2),
                width: inner.width.saturating_sub(2),
                height: 1,
            },
        );
    }
}

fn render_fundamentals(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(panels::title("Fundamentals", None, t), state.focused(1), t);
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let q = state
        .data
        .instruments
        .iter()
        .find(|q| q.symbol == state.selected_stock);
    let mut lines = Vec::new();
    if q.is_none() {
        lines.push(Line::from(Span::styled(
            "Fundamentals require a price/fundamental feed.",
            Style::default().fg(t.muted),
        )));
        for tag in ["EPS", "NAV", "P/E", "P/B", "Yield", "Day H/L", "Mkt cap"] {
            lines.push(Line::from(vec![
                Span::styled(format!("{:<10}", tag), Style::default().fg(t.muted)),
                Span::styled("unavailable", Style::default().fg(t.border)),
            ]));
        }
    }
    if let Some(q) = q {
        let rows = vec![
            ("Price", format!("{:.2}", q.price)),
            ("Change", pct(q.change_pct)),
            ("Volume", shapla_core::format::compact_f(q.volume)),
            (
                "Trades",
                if q.trade_count > 0 {
                    q.trade_count.to_string()
                } else {
                    "n/a".into()
                },
            ),
            ("Turnover", shapla_core::format::compact_f(q.turnover)),
            ("Sector", q.sector.clone()),
            ("Category", q.category.clone()),
            (
                "EPS",
                q.eps.map(|v| format!("{:.2}", v)).unwrap_or("n/a".into()),
            ),
            (
                "NAV",
                q.nav.map(|v| format!("{:.2}", v)).unwrap_or("n/a".into()),
            ),
            (
                "P/E",
                q.pe.map(|v| format!("{:.2}", v)).unwrap_or("n/a".into()),
            ),
            (
                "P/B",
                q.pb.map(|v| format!("{:.2}", v)).unwrap_or("n/a".into()),
            ),
            (
                "Yield",
                q.yield_pct
                    .map(|v| format!("{:.2}%", v))
                    .unwrap_or("n/a".into()),
            ),
            (
                if state.real_prices {
                    "Day H/L"
                } else {
                    "52w H/L"
                },
                format!("{:.2} / {:.2}", q.week52_high, q.week52_low),
            ),
            (
                "Mkt cap",
                if q.market_cap > 0.0 {
                    money(q.market_cap, state.number_mode)
                } else {
                    "n/a".into()
                },
            ),
        ];
        for (k, v) in rows {
            lines.push(Line::from(vec![
                Span::styled(format!("{:<10}", k), Style::default().fg(t.muted)),
                Span::styled(v, Style::default().fg(t.text)),
            ]));
        }
    }
    frame.render_widget(Paragraph::new(lines), block.inner(area));
}

fn render_history(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Dividend & bonus", None, t),
        state.focused(2),
        t,
    );
    crate::view::record_panel(state, 2, area);
    frame.render_widget(&block, area);
    let actions: Vec<_> = state
        .data
        .corporate_actions
        .iter()
        .filter(|a| a.symbol == state.selected_stock)
        .collect();
    let mut lines = if actions.is_empty() {
        vec![Line::from(Span::styled(
            "Dividend history requires a corporate-actions feed.",
            Style::default().fg(t.muted),
        ))]
    } else {
        actions
            .iter()
            .take(8)
            .map(|a| {
                Line::from(vec![
                    Span::styled(format!("{:<12}", a.date), Style::default().fg(t.muted)),
                    Span::styled(format!("{:<12}", a.kind), Style::default().fg(t.gold)),
                    Span::styled(
                        crate::view::truncate(&a.value, 20),
                        Style::default().fg(t.text),
                    ),
                ])
            })
            .collect()
    };
    for n in state
        .data
        .news
        .iter()
        .filter(|_| actions.is_empty())
        .filter(|n| {
            n.headline.to_ascii_lowercase().contains("dividend")
                || n.headline.to_ascii_lowercase().contains("bonus")
                || n.headline.to_ascii_lowercase().contains("record date")
        })
        .take(8)
    {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<12}", crate::view::truncate(&n.source, 11)),
                Style::default().fg(t.teal),
            ),
            Span::styled(
                crate::view::truncate(
                    &n.headline,
                    block.inner(area).width.saturating_sub(16) as usize,
                ),
                Style::default().fg(t.text),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), block.inner(area));
}

fn render_disclosures(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Disclosures & peers", None, t),
        state.focused(3),
        t,
    );
    crate::view::record_panel(state, 3, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    if let Some(book) = state
        .data
        .depth
        .iter()
        .find(|b| b.symbol == state.selected_stock)
    {
        let bid_qty: f64 = book.bids.iter().map(|p| p.1).sum();
        let ask_qty: f64 = book.asks.iter().map(|p| p.1).sum();
        let total = bid_qty + ask_qty;
        let imbalance = if total > 0.0 {
            (bid_qty - ask_qty) / total
        } else {
            0.0
        };
        let mut lines = vec![
            Line::from(Span::styled(
                "LEVEL-2 DEPTH (licensed feed)",
                Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!(
                    "Imbalance {:+.0}% · bids {} · asks {}",
                    imbalance * 100.0,
                    bid_qty as u64,
                    ask_qty as u64
                ),
                Style::default().fg(t.change_color(imbalance)),
            )),
        ];
        for (price, qty) in book.bids.iter().take(3) {
            lines.push(Line::from(Span::styled(
                format!("BID {:>9.2} × {:>8.0}", price, qty),
                Style::default().fg(t.up),
            )));
        }
        for (price, qty) in book.asks.iter().take(3) {
            lines.push(Line::from(Span::styled(
                format!("ASK {:>9.2} × {:>8.0}", price, qty),
                Style::default().fg(t.down),
            )));
        }
        frame.render_widget(Paragraph::new(lines), inner);
        return;
    }
    let source = if state.data.filings.is_empty() {
        state.data.news.iter().collect::<Vec<_>>()
    } else {
        state.data.filings.iter().collect::<Vec<_>>()
    };
    let mut lines: Vec<Line> = source
        .into_iter()
        .take(4)
        .map(|n| {
            Line::from(vec![
                Span::styled(format!("{} ", n.time), Style::default().fg(t.muted)),
                Span::styled(
                    crate::view::truncate(&n.headline, inner.width.saturating_sub(8) as usize),
                    Style::default().fg(t.text),
                ),
            ])
        })
        .collect();
    lines.push(Line::from(Span::styled(
        "─ peers ",
        Style::default().fg(t.muted),
    )));
    let sector = state
        .data
        .instruments
        .iter()
        .find(|q| q.symbol == state.selected_stock)
        .map(|q| q.sector.clone())
        .unwrap_or_default();
    for peer in state
        .data
        .instruments
        .iter()
        .filter(|q| q.sector == sector && q.symbol != state.selected_stock)
        .take(4)
    {
        lines.push(Line::from(vec![
            Span::styled(format!("{:12}", peer.symbol), Style::default().fg(t.gold)),
            Span::styled(format!("{:>8.2}", peer.price), Style::default().fg(t.text)),
            Span::styled(
                format!(" {}", pct(peer.change_pct)),
                Style::default().fg(t.change_color(peer.change_pct)),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}
