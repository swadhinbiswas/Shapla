use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_ui::panels;

use crate::model::AppState;

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let cols = Layout::horizontal([Constraint::Percentage(50), Constraint::Min(40)]).split(area);
    let left = panels::panel(panels::title("Key bindings", None, t), state.focused(0), t);
    crate::view::record_panel(state, 0, cols[0]);
    frame.render_widget(&left, cols[0]);
    let bindings = [
        ("1 – 0", "Switch page (on GEO: toggle layers 1–9)"),
        ("A", "Signal Analysis (derived from real feeds)"),
        ("Q", "Quant Workbench (microstructure, alpha, risk)"),
        (
            "R",
            "BD Quant Research (backtest engine, risk, validation, registry)",
        ),
        (
            ":paper",
            "Seal today's signals into the hash-chained ledger",
        ),
        (
            ":report",
            "Write a Markdown research report from real index history",
        ),
        ("S", "Sources & Health"),
        ("Tab / Shift+Tab", "Cycle panel focus"),
        ("h j k l / arrows", "Move selection / pan chart"),
        ("Enter", "Drill into stock / division → district"),
        ("v", "GEO: cycle division → district → upazila"),
        ("Esc", "GEO: back to division · otherwise Command Center"),
        ("/", "Fuzzy search tickers"),
        (":", "Command palette"),
        ("[ ]", "Chart timeframe"),
        ("c / i", "Chart type / indicators"),
        ("+ - / x", "Zoom / crosshair"),
        ("s / f", "Sort / filter tables"),
        ("w", "Add to watchlist"),
        ("Ctrl+N", "Edit note for current ticker"),
        ("e", "Export the current page (export(s)/ dir)"),
        ("a", "Portfolio: arm/mute the selected alert"),
        (
            ":stress tbill|fx|bank|off",
            "Apply an explicit scenario to real holdings",
        ),
        (
            ":alert LBL|cond",
            "index:/rate:/price: > <, circuit:any, disclosure:any",
        ),
        (":alerts reset", "Re-arm all alerts"),
        (":unwatch SYM", "Remove a ticker from the watchlist"),
        (":export kind", "Write brief/CSV/text snapshot to exports/"),
        (":ai", "Request AI summary (opt-in, AI-generated)"),
        ("r / t / m", "Refresh / theme / number mode"),
        ("Mouse click", "Focus the panel under the cursor"),
        ("Mouse wheel", "Move selection up/down"),
        ("Mouse drag", "Stock chart: move the crosshair"),
        ("q", "Quit"),
    ];
    let lines: Vec<Line> = bindings
        .iter()
        .map(|(k, v)| {
            Line::from(vec![
                Span::styled(
                    format!("{:<18}", k),
                    Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
                ),
                Span::styled(*v, Style::default().fg(t.text)),
            ])
        })
        .collect();
    frame.render_widget(Paragraph::new(lines), left.inner(cols[0]));

    let right = panels::panel(panels::title("About Shapla", None, t), false, t);
    frame.render_widget(&right, cols[1]);
    let lines = vec![
        Line::from(Span::styled(
            "SHAPLA TERMINAL",
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "Bangladesh Intelligence · v0.1.0",
            Style::default().fg(t.teal),
        )),
        Line::from(Span::styled("", Style::default())),
        Line::from(Span::styled(
            "A keyboard-first decision terminal for capital markets,",
            Style::default().fg(t.text),
        )),
        Line::from(Span::styled(
            "banking, macro economy, geography and news.",
            Style::default().fg(t.text),
        )),
        Line::from(Span::styled("", Style::default())),
        Line::from(Span::styled(
            "DISCLAIMER",
            Style::default().fg(t.warning).add_modifier(Modifier::BOLD),
        )),
        Line::from(Span::styled(
            "Data may be delayed, incomplete or unofficial. Always",
            Style::default().fg(t.text),
        )),
        Line::from(Span::styled(
            "verify against primary sources before acting.",
            Style::default().fg(t.text),
        )),
        Line::from(Span::styled(
            "Nothing here is investment advice.",
            Style::default().fg(t.text),
        )),
        Line::from(Span::styled("", Style::default())),
        Line::from(Span::styled(
            "Themes: shapla-dark · paper-light · high-contrast · colorblind",
            Style::default().fg(t.muted),
        )),
        Line::from(Span::styled(
            "Locale: BDT (৳), Asia/Dhaka (UTC+6), lakh/crore grouping",
            Style::default().fg(t.muted),
        )),
        Line::from(Span::styled(
            "Market week: Sunday–Thursday, 10:00–14:30 BST",
            Style::default().fg(t.muted),
        )),
    ];
    frame.render_widget(Paragraph::new(lines), right.inner(cols[1]));
}
