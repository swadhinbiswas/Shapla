//! One-shot research actions for unattended daily pipelines.
//!
//! Each action uses the current `DataSet` and the same code paths as the TUI,
//! so scheduled records cannot drift from interactive results.

use crate::{dataset_io, model::AppState, paper};

/// Run one action and return a short human-readable result.
pub fn run(action: &str, state: &AppState) -> Result<String, String> {
    match action {
        "paper" => {
            let (day, count) = paper::record(state)?;
            Ok(format!(
                "paper: {} sealed {} signals, chain records {}",
                day.date,
                day.signals.len(),
                count
            ))
        }
        "report" => {
            let text = shapla_core::research_report::generate(&state.data.indices);
            let dir = state.data_dir.join("reports");
            std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
            let path = dir.join(format!(
                "{}_index_research.md",
                chrono::Utc::now().format("%Y-%m-%d")
            ));
            std::fs::write(&path, text).map_err(|e| e.to_string())?;
            Ok(format!("report: {}", path.display()))
        }
        "site" => {
            let path = crate::site_io::write(state)?;
            Ok(format!("site: {}", path))
        }
        "dataset" => {
            let path = dataset_io::write(state)?;
            Ok(format!("dataset: {}", path.display()))
        }
        "all" => {
            let mut out = Vec::new();
            for a in ["dataset", "report", "site", "paper"] {
                out.push(run(a, state)?);
            }
            Ok(out.join("\n"))
        }
        other => Err(format!(
            "unknown action '{}' (use paper, report, dataset or all)",
            other
        )),
    }
}
