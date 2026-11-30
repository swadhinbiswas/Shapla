//! Research page — backtest engine, risk lab, validation and pre-registration.
//!
//! Nothing here presents synthetic market data as research. Historical metrics
//! are computed only from the exchange index-history feed when it is present.

use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_core::{backtest, research, risk, validation};
use shapla_ui::panels;

use crate::{model::AppState, view::truncate};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let rows = Layout::vertical([
        Constraint::Percentage(30),
        Constraint::Percentage(34),
        Constraint::Min(10),
    ])
    .split(area);
    let top = Layout::horizontal([Constraint::Percentage(52), Constraint::Min(30)]).split(rows[0]);
    let mid = Layout::horizontal([Constraint::Percentage(50), Constraint::Min(30)]).split(rows[1]);
    render_engine(frame, top[0], state);
    render_selftest(frame, top[1], state);
    render_risk(frame, mid[0], state);
    render_validation(frame, mid[1], state);
    render_registry(frame, rows[2], state);
}

fn kv(label: &str, value: String, color: ratatui::style::Color) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{:<22}", label), Style::default().fg(color)),
        Span::styled(
            value,
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
    ])
}

fn render_engine(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Backtest engine", Some(("regimes.yaml", t.gold)), t),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let r = backtest::latest_regime();
    let badge = if backtest::verified() {
        format!(
            "VERIFIED · {} sources · {}",
            backtest::sources().len(),
            backtest::verified_on_label()
        )
    } else {
        "UNVERIFIED — do not publish results".to_string()
    };
    let mut lines = vec![Line::from(Span::styled(
        badge,
        Style::default()
            .fg(if backtest::verified() {
                t.up
            } else {
                t.warning
            })
            .add_modifier(Modifier::BOLD),
    ))];
    if let Some(r) = r {
        let f = shapla_core::analytics::Friction::from_regime(r);
        let (buy, sell) = (f.buy_cost_pct(), f.sell_cost_pct());
        lines.extend([
            kv("Active regime", r.id.clone(), t.text),
            kv(
                "AIT (both sides)",
                format!("{:.2}%", r.ait_sell_pct),
                t.text,
            ),
            kv("All-in buy cost", format!("{:.4}%", buy), t.text),
            kv("All-in sell cost", format!("{:.4}%", sell), t.text),
            kv("Circuit (tiered)", backtest::circuit_summary(), t.text),
            kv(
                "Settlement",
                format!("T+{} / Z T+{}", r.settlement_days, r.settlement_days_z),
                t.text,
            ),
            kv(
                "Capital gains",
                format!(
                    "{:.0}% > ৳{:.0}L",
                    r.cgt_rate_pct,
                    r.cgt_exemption_bdt / 100_000.0
                ),
                t.text,
            ),
            kv(
                "Capacity policy",
                format!("{:.0}% ADV (assumption)", r.max_participation_pct),
                t.muted,
            ),
        ]);
    } else {
        lines.push(kv("Regime", "requires feed".into(), t.muted));
    }
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_selftest(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Engine self-check", Some(("unit-test fixture", t.teal)), t),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let check = backtest::engine_self_test();
    let color = if check.passed { t.up } else { t.warning };
    let lines = vec![
        Line::from(Span::styled(
            if check.passed {
                "PASS — engine matches arithmetic"
            } else {
                "FAIL — engine mismatch"
            },
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        )),
        Line::from("Buy 100 @ 100, sell 100 @ 110, long-only"),
        kv(
            "Expected net",
            format!("{:.4}%", check.expected_net_return * 100.0),
            t.text,
        ),
        kv(
            "Actual net",
            format!("{:.4}%", check.actual_net_return * 100.0),
            t.text,
        ),
        Line::from(Span::styled(
            "Synthetic fixture — NOT market data.",
            Style::default().fg(t.muted),
        )),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}

fn render_risk(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Risk lab", Some(("DSEX index history", t.teal)), t),
        state.focused(2),
        t,
    );
    crate::view::record_panel(state, 2, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let history: &[f64] = state
        .data
        .indices
        .first()
        .map(|i| i.history.as_slice())
        .unwrap_or(&[]);
    if history.len() < 20 {
        frame.render_widget(
            Paragraph::new(vec![
                Line::from(Span::styled(
                    "Historical price feed unavailable",
                    Style::default().fg(t.warning).add_modifier(Modifier::BOLD),
                )),
                Line::from(format!("Index history points: {}", history.len())),
                Line::from("Sharpe / Sortino / VaR / ES need daily closes."),
                Line::from("Enable a licensed history feed to populate."),
            ]),
            inner,
        );
        return;
    }
    let r = risk::returns(history);
    let moments = risk::higher_moments(&r);
    let (skew, kurt) = moments.unwrap_or((0.0, 0.0));
    let mut lines = vec![
        kv("Observations", r.len().to_string(), t.text),
        kv("Sharpe (ann.)", fmt(risk::sharpe(&r, 0.0, 252.0)), t.text),
        kv("Sortino (ann.)", fmt(risk::sortino(&r, 0.0, 252.0)), t.text),
        kv(
            "Max drawdown",
            fmt_pct_value(risk::max_drawdown(history).map(|(d, _)| d * 100.0)),
            t.warning,
        ),
        kv(
            "VaR 95% (daily)",
            fmt_pct_value(risk::value_at_risk(&r, 0.95).map(|v| v * 100.0)),
            t.warning,
        ),
        kv(
            "ES 95% (daily)",
            fmt_pct_value(risk::expected_shortfall(&r, 0.95).map(|v| v * 100.0)),
            t.warning,
        ),
        kv(
            "Skew / ex.kurt",
            format!("{:.2} / {:.2}", skew, kurt),
            t.muted,
        ),
    ];
    lines.push(Line::from(Span::styled(
        if r.len() < 60 {
            "Short sample — interpret cautiously. Benchmark: DSEX, no costs."
        } else {
            "Benchmark: DSEX · no cost assumptions applied here."
        },
        Style::default().fg(if r.len() < 60 { t.warning } else { t.muted }),
    )));
    frame.render_widget(Paragraph::new(lines), inner);
}

fn fmt(v: Option<f64>) -> String {
    v.map(|x| format!("{:.2}", x))
        .unwrap_or_else(|| "n/a".into())
}

fn fmt_pct_value(v: Option<f64>) -> String {
    v.map(|x| format!("{:.2}%", x))
        .unwrap_or_else(|| "n/a".into())
}

fn render_validation(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Validation protocol", Some(("anti-overfitting", t.gold)), t),
        state.focused(3),
        t,
    );
    crate::view::record_panel(state, 3, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let history: &[f64] = state
        .data
        .indices
        .first()
        .map(|i| i.history.as_slice())
        .unwrap_or(&[]);
    let n = history.len();
    // Scale the protocol to the available sample; make the actual sizes visible.
    let train = (n * 3 / 5).max(10);
    let test = (n / 5).max(3);
    let folds = validation::walk_forward(n, train, test, test, 3);
    let trials = research::total_trials();
    let r = risk::returns(history);
    let dsr = if r.len() >= 20 {
        let m = risk::higher_moments(&r).unwrap_or((0.0, 0.0));
        risk::deflated_sharpe_ratio(
            // DSR expects the Sharpe at the same periodicity as the moments.
            risk::sharpe(&r, 0.0, 1.0).unwrap_or(0.0),
            trials,
            m.0,
            m.1,
            r.len(),
        )
    } else {
        None
    };
    let ci = if r.len() >= 20 {
        validation::bootstrap_ci(&r, 500, 7, 0.95)
    } else {
        None
    };
    let lines = vec![
        kv("History points", n.to_string(), t.text),
        kv("Walk-forward folds", folds.len().to_string(), t.text),
        kv(
            "Train/test/embargo",
            format!("{} / {} / 3 bars", train, test),
            t.muted,
        ),
        kv("Registered trials", trials.to_string(), t.text),
        kv("Deflated Sharpe", fmt_pct(dsr), t.teal),
        kv(
            "Bootstrap CI 95%",
            ci.map(|(a, b)| format!("{:.2}%..{:.2}%", a * 100.0, b * 100.0))
                .unwrap_or_else(|| "n/a".into()),
            t.text,
        ),
        Line::from(Span::styled(
            "Test set opened once, at final evaluation.",
            Style::default().fg(t.warning),
        )),
        Line::from(Span::styled(
            "Real DSEX history — :report writes the full Markdown study.",
            Style::default().fg(t.teal),
        )),
    ];
    frame.render_widget(Paragraph::new(lines), inner);
}

fn fmt_pct(v: Option<f64>) -> String {
    v.map(|x| format!("{:.1}% probability", x * 100.0))
        .unwrap_or_else(|| "n/a".into())
}

fn render_registry(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title(
            "Pre-registered experiments",
            Some(("sha256 sealed", t.gold)),
            t,
        ),
        state.focused(4),
        t,
    );
    crate::view::record_panel(state, 4, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut lines = vec![Line::from(vec![
        Span::styled(
            format!("{:<4}", "ID"),
            Style::default().fg(t.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("{:<12}", "REGISTERED"), Style::default().fg(t.gold)),
        Span::styled(format!("{:<8}", "STATUS"), Style::default().fg(t.gold)),
        Span::styled("TITLE / HYPOTHESIS SEAL", Style::default().fg(t.gold)),
    ])];
    for e in research::experiments() {
        let ok = research::is_intact(e);
        let seal = if ok { "INTACT" } else { "TAMPERED" };
        lines.push(Line::from(vec![
            Span::styled(format!("{:<4}", e.id), Style::default().fg(t.teal)),
            Span::styled(
                format!("{:<12}", e.registered),
                Style::default().fg(t.muted),
            ),
            Span::styled(
                format!("{:<8}", seal),
                Style::default().fg(if ok { t.up } else { t.warning }),
            ),
            Span::styled(
                truncate(&e.title, inner.width.saturating_sub(28) as usize),
                Style::default().fg(t.text),
            ),
        ]));
    }
    let (records, intact) = crate::paper::status(state);
    lines.push(Line::from(Span::styled(
        format!(
            "Paper ledger: {} dated record(s) · chain {} · :paper seals today's signals",
            records,
            if intact { "INTACT" } else { "BROKEN" }
        ),
        Style::default().fg(if intact { t.teal } else { t.warning }),
    )));
    lines.push(Line::from(Span::styled(
        "Failed experiments will be published — negative results are evidence.",
        Style::default().fg(t.muted),
    )));
    frame.render_widget(Paragraph::new(lines), inner);
}
