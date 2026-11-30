//! Exports: markdown brief, CSV snapshots and a text screen capture.

use std::path::PathBuf;

use anyhow::{anyhow, Context, Result};
use ratatui::{backend::TestBackend, Terminal};
use shapla_core::brief;

use crate::model::{AppState, Page};

pub fn snapshot_text(state: &AppState) -> String {
    let backend = TestBackend::new(160, 45);
    let mut terminal = match Terminal::new(backend) {
        Ok(t) => t,
        Err(_) => return String::new(),
    };
    if terminal.draw(|f| crate::view::render(f, state)).is_err() {
        return String::new();
    }
    let buffer = terminal.backend().buffer();
    let mut out = String::new();
    for y in 0..buffer.area.height {
        for x in 0..buffer.area.width {
            out.push_str(buffer[(x, y)].symbol());
        }
        out.push('\n');
    }
    out
}

/// Default export kind for the page the user is looking at.
pub fn kind_for_page(page: Page) -> &'static str {
    match page {
        Page::CommandCenter | Page::CalendarBrief => "brief",
        Page::Markets | Page::Screener | Page::Stock => "instruments",
        Page::FixedIncomeFx => "rates",
        Page::Macro => "brief",
        Page::Geo => "screen",
        Page::News => "news",
        Page::Portfolio => "holdings",
        Page::Analysis | Page::Quant | Page::Research | Page::Sources | Page::Help => "screen",
    }
}

/// Export whatever the current page represents.
pub fn write_for_page(state: &AppState) -> Result<PathBuf> {
    write(state, kind_for_page(state.page))
}

/// Write an export into `<data-dir>/exports` and return the path.
pub fn write(state: &AppState, kind: &str) -> Result<PathBuf> {
    let (extension, body) = match kind {
        "brief" => ("md", brief::generate(&state.data, state.number_mode)),
        "news" => ("md", brief::news_markdown(&state.data)),
        "holdings" => ("csv", brief::holdings_csv(&state.data)),
        "watchlist" => ("csv", brief::watchlist_csv(&state.watchlist, &state.data)),
        "instruments" => ("csv", brief::instruments_csv(&state.data)),
        "rates" => ("csv", brief::rates_csv(&state.data)),
        "screen" => ("txt", snapshot_text(state)),
        other => return Err(anyhow!("unknown export type: {}", other)),
    };
    let dir = state.data_dir.join("exports");
    std::fs::create_dir_all(&dir).context("creating export directory")?;
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let path = dir.join(format!("shapla-{}-{}.{}", kind, stamp, extension));
    std::fs::write(&path, body).with_context(|| format!("writing {}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::AppState;
    use shapla_data::mock::{build_snapshot, default_notes};

    #[test]
    fn snapshot_captures_current_screen() {
        let state = AppState::new(
            build_snapshot(0),
            default_notes(),
            true,
            false,
            false,
            false,
        );
        let text = snapshot_text(&state);
        assert!(text.contains("SHAPLA"));
        assert!(text.lines().count() >= 40);
    }

    #[test]
    fn writes_files() {
        let mut state = AppState::new(
            build_snapshot(0),
            default_notes(),
            true,
            false,
            false,
            false,
        );
        let dir = std::env::temp_dir().join(format!("shapla-export-{}", std::process::id()));
        state.data_dir = dir.clone();
        for kind in [
            "brief",
            "holdings",
            "watchlist",
            "instruments",
            "news",
            "screen",
        ] {
            let path = write(&state, kind).unwrap();
            assert!(path.exists(), "{} was not written", kind);
            assert!(std::fs::read_to_string(path).unwrap().len() > 40);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
