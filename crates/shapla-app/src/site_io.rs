//! Write the static HTML dashboard from the live DataSet.

use std::fs;

use shapla_core::site;

use crate::model::AppState;

pub fn write(state: &AppState) -> Result<String, String> {
    let dir = state.data_dir.join("site");
    fs::create_dir_all(&dir).map_err(|e| format!("create site dir: {}", e))?;
    let text = site::render(&state.data, "paper/2026-11-30_bangladesh_index_signals.md");
    let path = dir.join("index.html");
    fs::write(&path, text).map_err(|e| format!("write site: {}", e))?;
    Ok(path.display().to_string())
}
