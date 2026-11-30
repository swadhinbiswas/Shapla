//! Shared panel chrome and small text helpers.

use ratatui::{
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders},
};

use crate::theme::Theme;

pub fn panel<'a>(title: impl Into<Line<'a>>, focused: bool, theme: &Theme) -> Block<'a> {
    let border = if focused {
        Style::default().fg(theme.focus)
    } else {
        Style::default().fg(theme.border)
    };
    Block::default()
        .borders(Borders::ALL)
        .border_type(if focused {
            BorderType::Thick
        } else {
            BorderType::Rounded
        })
        .border_style(border)
        .title(title)
}

pub fn title(
    main: &str,
    badge: Option<(&str, ratatui::style::Color)>,
    theme: &Theme,
) -> Line<'static> {
    let mut spans = vec![Span::styled(
        format!(" {} ", main),
        Style::default().fg(theme.gold).add_modifier(Modifier::BOLD),
    )];
    if let Some((text, color)) = badge {
        spans.push(Span::styled(
            format!(" {} ", text),
            Style::default().fg(color),
        ));
    }
    Line::from(spans)
}

pub fn kv<'a>(key: &'a str, value: String, theme: &Theme) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("{:<18}", key), Style::default().fg(theme.muted)),
        Span::styled(value, Style::default().fg(theme.text)),
    ])
}
