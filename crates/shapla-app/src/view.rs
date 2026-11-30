//! Pure renderer: draws the header, dispatches to the active page, then paints
//! overlays. No state mutation happens here.

use ratatui::{
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap},
    Frame,
};
use shapla_core::market;

use crate::{
    model::{AppState, Page},
    pages,
};

pub fn render(frame: &mut Frame, state: &AppState) {
    state.panel_areas.borrow_mut().clear();
    let theme = state.current_theme();
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.background)),
        frame.area(),
    );

    let chunks = Layout::vertical([
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(1),
    ])
    .split(frame.area());
    render_header(frame, chunks[0], state);

    if frame.area().width < 100 || frame.area().height < 24 {
        let msg = Paragraph::new(vec![
            Line::from(Span::styled(
                "SHAPLA needs a larger terminal",
                Style::default()
                    .fg(theme.warning)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from("Recommended 160×45, minimum 100×24. Resize and press any key."),
        ])
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
        frame.render_widget(msg, chunks[1]);
    } else {
        match state.page {
            Page::CommandCenter => pages::command_center::render(frame, chunks[1], state),
            Page::Markets => pages::markets::render(frame, chunks[1], state),
            Page::Stock => pages::stock::render(frame, chunks[1], state),
            Page::Screener => pages::screener::render(frame, chunks[1], state),
            Page::FixedIncomeFx => pages::fixed_income::render(frame, chunks[1], state),
            Page::Macro => pages::macro_page::render(frame, chunks[1], state),
            Page::Geo => pages::geo::render(frame, chunks[1], state),
            Page::News => pages::news::render(frame, chunks[1], state),
            Page::Portfolio => pages::portfolio::render(frame, chunks[1], state),
            Page::CalendarBrief => pages::calendar::render(frame, chunks[1], state),
            Page::Analysis => pages::analysis::render(frame, chunks[1], state),
            Page::Quant => pages::quant::render(frame, chunks[1], state),
            Page::Research => pages::research::render(frame, chunks[1], state),
            Page::Sources => pages::sources::render(frame, chunks[1], state),
            Page::Help => pages::help::render(frame, chunks[1], state),
        }
    }

    render_footer(frame, chunks[2], state);
    render_overlays(frame, state);
}

fn render_header(frame: &mut Frame, area: Rect, state: &AppState) {
    let theme = state.current_theme();
    let status = market::status_now();
    let status_color = match status {
        market::MarketStatus::Open => theme.up,
        market::MarketStatus::PreOpen => theme.warning,
        _ => theme.muted,
    };
    let exchange_phase = state
        .data
        .session_phase
        .as_deref()
        .map(|p| p.to_ascii_uppercase());
    let delay = if state.open_data {
        "REAL / OPEN DATA"
    } else if state.real_prices {
        "REAL / DELAYED"
    } else if state.live_fx {
        "FX LIVE / REST MOCK"
    } else if state.live {
        "MIXED / DELAYED"
    } else {
        "CACHED / DELAYED"
    };
    let line = Line::from(vec![
        Span::styled(
            " SHAPLA ",
            Style::default()
                .fg(theme.background)
                .bg(theme.gold)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " ◆ Bangladesh Intelligence ",
            Style::default().fg(theme.teal),
        ),
        Span::styled(market::dhaka_stamp(), Style::default().fg(theme.text)),
        Span::styled("   DSE ", Style::default().fg(theme.muted)),
        Span::styled(
            exchange_phase.unwrap_or_else(|| status.label().to_string()),
            Style::default()
                .fg(status_color)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!("   data: {}   ", delay),
            Style::default().fg(theme.warning),
        ),
        Span::styled(&state.provider_name, Style::default().fg(theme.muted)),
        Span::styled(
            state
                .data
                .as_of
                .as_deref()
                .map(|s| format!("   as of {}", s))
                .unwrap_or_else(|| "   as of: feed timestamp unavailable".into()),
            Style::default().fg(theme.muted),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(line).style(Style::default().bg(theme.panel)),
        area,
    );
}

fn render_footer(frame: &mut Frame, area: Rect, state: &AppState) {
    let theme = state.current_theme();
    let hints = "1-0 pages · A analysis · Q quant · R research · Tab focus · hjkl move · Enter open · / find · : cmd · e export · [ ] tf · r refresh · t theme · S src · ? help · q quit";
    let line = Line::from(vec![
        Span::styled(
            format!(" {} ", state.page.title()),
            Style::default().fg(theme.gold).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("│ {}", hints), Style::default().fg(theme.muted)),
        Span::styled(
            format!("│ pf {} ", state.focus_panel + 1),
            Style::default().fg(theme.teal),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(line).style(Style::default().bg(theme.panel)),
        area,
    );
}

fn render_overlays(frame: &mut Frame, state: &AppState) {
    let theme = state.current_theme();
    if state.command_open {
        let area = centered(frame.area(), 78, 10);
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .border_style(Style::default().fg(theme.gold))
            .title(" Command palette  ")
            .style(Style::default().bg(theme.panel));
        frame.render_widget(block, area);
        let inner = area.inner(ratatui::layout::Margin {
            horizontal: 2,
            vertical: 1,
        });
        let input = Paragraph::new(vec![
            Line::from(Span::styled(": ", Style::default().fg(theme.gold))),
            Line::from(Span::styled(
                &state.command_input,
                Style::default().fg(theme.text),
            )),
            Line::from(Span::styled(
                "stock GP · goto geo · fx · theme dark · watch GP · note · alert LBL|index:DSEX > 5500",
                Style::default().fg(theme.muted),
            )),
            Line::from(Span::styled(
                "export brief|holdings|watchlist|instruments|news|screen · ai · refresh · quit",
                Style::default().fg(theme.muted),
            )),
        ])
        .wrap(Wrap { trim: false });
        frame.render_widget(input, inner);
    }
    if state.search_open {
        let area = centered(frame.area(), 64, 7);
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .border_style(Style::default().fg(theme.teal))
            .title(" Search tickers  ")
            .style(Style::default().bg(theme.panel));
        frame.render_widget(block, area);
        let inner = area.inner(ratatui::layout::Margin {
            horizontal: 2,
            vertical: 1,
        });
        let matches: Vec<Line> = state
            .data
            .instruments
            .iter()
            .filter(|q| {
                q.symbol.contains(&state.search_input.to_ascii_uppercase())
                    || q.name
                        .to_ascii_uppercase()
                        .contains(&state.search_input.to_ascii_uppercase())
            })
            .take(3)
            .map(|q| {
                Line::from(vec![
                    Span::styled(format!("{:12}", q.symbol), Style::default().fg(theme.gold)),
                    Span::styled(
                        format!("{:28}", truncate(&q.name, 27)),
                        Style::default().fg(theme.text),
                    ),
                    Span::styled(
                        format!("{:>9.2}", q.price),
                        Style::default().fg(theme.change_color(q.change_pct)),
                    ),
                ])
            })
            .collect();
        let mut lines = vec![Line::from(vec![
            Span::styled("/ ", Style::default().fg(theme.teal)),
            Span::styled(&state.search_input, Style::default().fg(theme.text)),
        ])];
        lines.extend(matches);
        frame.render_widget(Paragraph::new(lines), inner);
    }
    if state.note_open {
        let area = centered(frame.area(), 80, 60);
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .border_style(Style::default().fg(theme.gold))
            .title(format!(" Notes · {}  (Esc saves) ", state.note_key))
            .style(Style::default().bg(theme.panel));
        frame.render_widget(block, area);
        let inner = area.inner(ratatui::layout::Margin {
            horizontal: 2,
            vertical: 1,
        });
        frame.render_widget(
            Paragraph::new(state.note_text.clone()).wrap(Wrap { trim: false }),
            inner,
        );
    }
    if let Some((left, right)) = &state.compare {
        let area = centered(frame.area(), 88, 18);
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .border_style(Style::default().fg(theme.gold))
            .title(format!(" Compare {} vs {}  (Esc closes) ", left, right))
            .style(Style::default().bg(theme.panel));
        frame.render_widget(&block, area);
        #[allow(clippy::type_complexity)]
        let rows: [(&str, fn(&shapla_core::Quote) -> String); 10] = [
            ("Price", |q: &shapla_core::Quote| format!("{:.2}", q.price)),
            ("Change", |q: &shapla_core::Quote| {
                shapla_core::format::pct_symbol(q.change_pct, 2)
            }),
            ("Sector", |q: &shapla_core::Quote| q.sector.clone()),
            ("Category", |q: &shapla_core::Quote| q.category.clone()),
            ("Volume", |q: &shapla_core::Quote| {
                shapla_core::format::compact_f(q.volume)
            }),
            ("Turnover", |q: &shapla_core::Quote| {
                shapla_core::format::compact_f(q.turnover)
            }),
            ("P/E", |q: &shapla_core::Quote| {
                q.pe.map(|v| format!("{:.1}", v))
                    .unwrap_or("unavailable".into())
            }),
            ("NAV", |q: &shapla_core::Quote| {
                q.nav
                    .map(|v| format!("{:.2}", v))
                    .unwrap_or("unavailable".into())
            }),
            ("Yield", |q: &shapla_core::Quote| {
                q.yield_pct
                    .map(|v| format!("{:.1}%", v))
                    .unwrap_or("unavailable".into())
            }),
            ("52w H/L", |q: &shapla_core::Quote| {
                format!("{:.2}/{:.2}", q.week52_high, q.week52_low)
            }),
        ];
        let mut lines = Vec::new();
        for (label, pick) in rows {
            let a = state
                .data
                .instruments
                .iter()
                .find(|q| &q.symbol == left)
                .map(pick)
                .unwrap_or_else(|| "n/a".into());
            let b = state
                .data
                .instruments
                .iter()
                .find(|q| &q.symbol == right)
                .map(pick)
                .unwrap_or_else(|| "n/a".into());
            lines.push(Line::from(vec![
                Span::styled(format!("{:<12}", label), Style::default().fg(theme.muted)),
                Span::styled(
                    format!("{:<18}", truncate(&a, 17)),
                    Style::default().fg(theme.gold),
                ),
                Span::styled(truncate(&b, 30), Style::default().fg(theme.text)),
            ]));
        }
        frame.render_widget(Paragraph::new(lines), block.inner(area));
    }
    if let Some(text) = &state.calc_text {
        let width = 72u16.min(frame.area().width.saturating_sub(2));
        let area = centered(frame.area(), width, 13);
        frame.render_widget(Clear, area);
        let block = Block::default()
            .borders(Borders::ALL)
            .border_type(BorderType::Double)
            .border_style(Style::default().fg(theme.teal))
            .title(" Execution & friction calculator (Esc closes) ")
            .style(Style::default().bg(theme.panel));
        frame.render_widget(&block, area);
        let lines = text
            .lines()
            .map(|l| Line::from(Span::styled(l.to_string(), Style::default().fg(theme.text))))
            .collect::<Vec<_>>();
        frame.render_widget(Paragraph::new(lines), block.inner(area));
    }
    if let Some((message, at)) = &state.toast {
        if at.elapsed().as_secs() < 4 {
            let text = format!(" {} ", message);
            let width = (text.len() as u16 + 2).min(frame.area().width);
            let area = Rect {
                x: frame.area().right().saturating_sub(width + 1),
                y: frame.area().bottom().saturating_sub(3),
                width,
                height: 1,
            };
            frame.render_widget(Clear, area);
            frame.render_widget(
                Paragraph::new(text).style(
                    Style::default()
                        .fg(theme.background)
                        .bg(theme.teal)
                        .add_modifier(Modifier::BOLD),
                ),
                area,
            );
        }
    }
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let w = width.min(area.width.saturating_sub(2)).max(8);
    let h = height.min(area.height.saturating_sub(2)).max(3);
    Rect {
        x: area.x + (area.width.saturating_sub(w)) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}

/// Record a rendered panel's rectangle so mouse clicks can target it.
pub fn record_panel(state: &AppState, index: usize, area: Rect) {
    state.panel_areas.borrow_mut().push((index, area));
}

/// Find the panel under a terminal cell, using the rectangles recorded by the
/// most recent render. Falls back to `None` before the first frame.
pub fn panel_at(state: &AppState, column: u16, row: u16) -> Option<usize> {
    state.panel_areas.borrow().iter().find_map(|(index, area)| {
        area.contains(ratatui::layout::Position { x: column, y: row })
            .then_some(*index)
    })
}

pub fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max.saturating_sub(1)).collect::<String>() + "…"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AppState;
    use ratatui::{backend::TestBackend, Terminal};
    use shapla_data::mock::{build_snapshot, default_notes};

    /// Render every page at three layout sizes. This is a structural snapshot:
    /// it fails on a panic, an empty buffer or a page that forgot to draw.
    #[test]
    fn all_pages_render_at_three_sizes() {
        for (w, h) in [(160, 45), (120, 35), (100, 30)] {
            for page in [
                Page::CommandCenter,
                Page::Markets,
                Page::Stock,
                Page::Screener,
                Page::FixedIncomeFx,
                Page::Macro,
                Page::Geo,
                Page::News,
                Page::Portfolio,
                Page::CalendarBrief,
                Page::Analysis,
                Page::Quant,
                Page::Research,
                Page::Sources,
                Page::Help,
            ] {
                let mut state = AppState::new(
                    build_snapshot(1),
                    default_notes(),
                    true,
                    false,
                    false,
                    false,
                );
                state.page = page;
                let backend = TestBackend::new(w, h);
                let mut terminal = Terminal::new(backend).unwrap();
                terminal.draw(|f| render(f, &state)).unwrap();
                let buf = terminal.backend().buffer();
                let painted = buf.content().iter().filter(|c| c.symbol() != " ").count();
                assert!(
                    painted > 200,
                    "page {:?} at {}x{} painted only {} cells",
                    page,
                    w,
                    h,
                    painted
                );
            }
        }
    }

    #[test]
    fn mouse_hit_testing_uses_rendered_panels() {
        let state = AppState::new(
            build_snapshot(0),
            default_notes(),
            true,
            false,
            false,
            false,
        );
        let mut terminal = Terminal::new(TestBackend::new(160, 45)).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
        let areas = state.panel_areas.borrow();
        assert!(
            areas.len() >= 6,
            "expected 6 command-center panels, got {}",
            areas.len()
        );
        let (index, rect) = areas[0];
        drop(areas);
        assert_eq!(panel_at(&state, rect.x + 1, rect.y + 1), Some(index));
        assert_eq!(panel_at(&state, 0, 0), None);
    }

    #[test]
    fn panel_counts_match_declared_counts() {
        for page in [
            Page::CommandCenter,
            Page::Markets,
            Page::Stock,
            Page::Screener,
            Page::FixedIncomeFx,
            Page::Macro,
            Page::Geo,
            Page::News,
            Page::Portfolio,
            Page::CalendarBrief,
            Page::Analysis,
            Page::Quant,
            Page::Research,
            Page::Sources,
            Page::Help,
        ] {
            let mut state = AppState::new(
                build_snapshot(0),
                default_notes(),
                true,
                false,
                false,
                false,
            );
            state.page = page;
            let mut terminal = Terminal::new(TestBackend::new(160, 45)).unwrap();
            terminal.draw(|f| render(f, &state)).unwrap();
            let count = state.panel_areas.borrow().len();
            assert_eq!(
                count,
                page.panel_count(),
                "page {:?} recorded {} panels",
                page,
                count
            );
        }
    }

    #[test]
    fn all_pages_render_with_no_data() {
        for page in [
            Page::CommandCenter,
            Page::Markets,
            Page::Stock,
            Page::Screener,
            Page::FixedIncomeFx,
            Page::Macro,
            Page::Geo,
            Page::News,
            Page::Portfolio,
            Page::CalendarBrief,
            Page::Analysis,
            Page::Quant,
            Page::Research,
            Page::Sources,
            Page::Help,
        ] {
            let mut state = AppState::new(
                shapla_data::empty::empty_snapshot(),
                vec![],
                false,
                false,
                false,
                false,
            );
            state.page = page;
            let mut terminal = Terminal::new(TestBackend::new(160, 45)).unwrap();
            terminal.draw(|f| render(f, &state)).unwrap();
        }
    }

    #[test]
    fn command_center_snapshot() {
        let state = AppState::new(
            shapla_data::empty::empty_snapshot(),
            vec![],
            false,
            false,
            false,
            false,
        );
        let text = crate::export::snapshot_text(&state);
        // The first line contains the live clock; assert the stable remainder.
        let stable = text.lines().skip(1).collect::<Vec<_>>().join("\n");
        insta::assert_snapshot!(stable);
    }

    #[test]
    fn overlays_render() {
        let mut state = AppState::new(
            build_snapshot(0),
            default_notes(),
            true,
            false,
            false,
            false,
        );
        state.command_open = true;
        state.command_input = "stock GP".into();
        let mut terminal = Terminal::new(TestBackend::new(160, 45)).unwrap();
        terminal.draw(|f| render(f, &state)).unwrap();
        state.command_open = false;
        state.search_open = true;
        state.search_input = "GP".into();
        terminal.draw(|f| render(f, &state)).unwrap();
        state.search_open = false;
        state.note_open = true;
        state.note_text = "# GP\nTest".into();
        terminal.draw(|f| render(f, &state)).unwrap();
    }
}
