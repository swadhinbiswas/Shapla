//! Quant Workbench: research computed from the DSE snapshot.

use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_core::quant;
use shapla_ui::{draw, panels};

use crate::{model::AppState, view::truncate};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let rows = Layout::vertical([Constraint::Percentage(38), Constraint::Min(10)]).split(area);
    let top = Layout::horizontal([Constraint::Percentage(50), Constraint::Min(30)]).split(rows[0]);
    let bot = Layout::horizontal([
        Constraint::Percentage(34),
        Constraint::Percentage(36),
        Constraint::Min(24),
    ])
    .split(rows[1]);
    render_micro(frame, top[0], state);
    render_breadth(frame, top[1], state);
    render_liquidity(frame, bot[0], state);
    render_alpha(frame, bot[1], state);
    render_risk(frame, bot[2], state);
}

fn render_micro(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Market microstructure", Some(("DSE derived", t.teal)), t),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let m = quant::microstructure(&state.data);
    let fmt = |v: Option<f64>, suffix: &str| -> String {
        v.map(|x| format!("{:.2}{}", x, suffix))
            .unwrap_or_else(|| "unavailable".into())
    };
    let lines = vec![
        row("Participation", fmt(m.participation_pct, "%"), t.text),
        row(
            "Turnover velocity",
            fmt(m.turnover_velocity_bps, " bps"),
            t.text,
        ),
        row(
            "Avg ticket",
            fmt(m.avg_trade_bdt.map(|v| v / 1000.0), "K BDT"),
            t.text,
        ),
        row("VWAP proxy", fmt(m.vwap_proxy, " BDT"), t.text),
        row(
            "Breadth ratio",
            fmt(m.breadth_ratio.map(|v| v * 100.0), "%"),
            t.text,
        ),
        row(
            "Breadth thrust",
            fmt(m.thrust_pct, "%"),
            t.change_color(m.thrust_pct.unwrap_or(0.0)),
        ),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}

fn row(label: &str, value: String, color: ratatui::style::Color) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{:<20}", label), Style::default().fg(color)),
        Span::styled(
            value,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
    ])
}

fn render_breadth(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Breadth impulse", Some(("10d McClellan-style", t.teal)), t),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    if state.data.daily_adv.len() < 3 {
        frame.render_widget(Paragraph::new("Daily breadth history unavailable"), inner);
        return;
    }
    let values = quant::breadth_impulse(&state.data.daily_adv, &state.data.daily_dec);
    draw::line_chart(frame.buffer_mut(), inner, &values, t.teal, t.muted);
    let z = quant::latest_zscore(&state.data.turnover_history);
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!(
                "Turnover z-score {}",
                z.map(|v| format!("{:+.2}", v))
                    .unwrap_or_else(|| "n/a".into())
            ),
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

fn render_liquidity(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title(
            "Liquidity concentration",
            Some(("turnover share", t.gold)),
            t,
        ),
        state.focused(2),
        t,
    );
    crate::view::record_panel(state, 2, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let sectors = quant::sector_analytics(&state.data.instruments);
    if sectors.is_empty() {
        frame.render_widget(Paragraph::new("No sector data available"), inner);
        return;
    }
    let shares: Vec<f64> = sectors.iter().map(|s| s.liquidity_share).collect();
    let hhi = quant::hhi(&shares).unwrap_or(0.0);
    let mut lines = vec![Line::from(Span::styled(
        format!("HHI {:.3} · {} sectors", hhi, sectors.len()),
        Style::default().fg(t.warning),
    ))];
    for s in sectors
        .iter()
        .take(inner.height.saturating_sub(1) as usize / 2)
    {
        lines.push(Line::from(vec![
            Span::styled(
                format!("{:<14}", truncate(&s.name, 13)),
                Style::default().fg(t.text),
            ),
            Span::styled(
                format!("{:>5.1}%  {:+.2}%", s.liquidity_share, s.weighted_return),
                Style::default().fg(t.gold),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_alpha(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title(
            "Cross-sectional alpha",
            Some(("composite score", t.teal)),
            t,
        ),
        state.focused(3),
        t,
    );
    crate::view::record_panel(state, 3, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let sectors = quant::sector_analytics(&state.data.instruments);
    let mut turnover_ranks: Vec<f64> = state.data.instruments.iter().map(|q| q.turnover).collect();
    turnover_ranks.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = turnover_ranks.len().max(1);
    let mut ranked: Vec<_> = state
        .data
        .instruments
        .iter()
        .filter_map(|q| {
            // True cross-sectional percentile, not a share of market turnover.
            let rank = turnover_ranks.partition_point(|v| *v < q.turnover);
            let liq = rank as f64 / n as f64 * 100.0;
            let sector_rs = sectors
                .iter()
                .find(|s| s.name == q.sector)
                .map(|s| s.weighted_return)
                .unwrap_or(0.0);
            quant::composite_score(q, liq, sector_rs).map(|score| (q, score))
        })
        .collect();
    ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    if ranked.is_empty() {
        frame.render_widget(Paragraph::new("No price feed available"), inner);
        return;
    }
    let mut lines = vec![Line::from(vec![
        Span::styled(
            format!("{:<12}", "TICKER"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("{:>6}", "SCORE"), Style::default().fg(t.gold)),
        Span::styled(format!("{:>8}", "CHG%"), Style::default().fg(t.gold)),
        Span::styled(format!("{:>7}", "GAP%"), Style::default().fg(t.gold)),
        Span::styled(format!("{:>7}", "POS"), Style::default().fg(t.gold)),
    ])];
    for (q, score) in ranked.iter().take(inner.height.saturating_sub(1) as usize) {
        let m = quant::instrument_metrics(q);
        lines.push(Line::from(vec![
            Span::styled(format!("{:<12}", q.symbol), Style::default().fg(t.gold)),
            Span::styled(format!("{:>6.1}", score), Style::default().fg(t.text)),
            Span::styled(
                format!("{:>8}", shapla_core::format::pct_symbol(q.change_pct, 1)),
                Style::default().fg(t.change_color(q.change_pct)),
            ),
            Span::styled(
                format!(
                    "{:>7}",
                    m.gap_pct
                        .map(|v| format!("{:+.1}", v))
                        .unwrap_or("n/a".into())
                ),
                Style::default().fg(t.muted),
            ),
            Span::styled(
                format!(
                    "{:>7}",
                    m.close_position
                        .map(|v| format!("{:.0}%", v * 100.0))
                        .unwrap_or("n/a".into())
                ),
                Style::default().fg(t.teal),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_risk(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Risk dashboard", Some(("DSE derived", t.warning)), t),
        state.focused(4),
        t,
    );
    crate::view::record_panel(state, 4, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let circuits = quant::circuit_candidates(&state.data.instruments);
    let m = quant::microstructure(&state.data);
    let z = quant::latest_zscore(&state.data.turnover_history);
    let mut lines = vec![
        Line::from(Span::styled(
            format!("Circuit/floor candidates: {}", circuits.len()),
            Style::default().fg(if circuits.is_empty() { t.up } else { t.warning }),
        )),
        Line::from(Span::styled(
            format!(
                "Turnover z: {}",
                z.map(|v| format!("{:+.2}", v))
                    .unwrap_or_else(|| "n/a".into())
            ),
            Style::default().fg(t.text),
        )),
        Line::from(Span::styled(
            format!(
                "Breadth: {}",
                m.breadth_ratio
                    .map(|v| format!("{:.0}%", v * 100.0))
                    .unwrap_or_else(|| "n/a".into())
            ),
            Style::default().fg(t.text),
        )),
    ];
    for q in circuits
        .iter()
        .take(inner.height.saturating_sub(3) as usize)
    {
        lines.push(Line::from(vec![
            Span::styled(format!("{:<12}", q.symbol), Style::default().fg(t.gold)),
            Span::styled(
                shapla_core::format::pct_symbol(q.change_pct, 2),
                Style::default().fg(t.change_color(q.change_pct)),
            ),
        ]));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}
