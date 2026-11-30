//! Write the versioned, checksummed dataset from the live DataSet.

use std::{fs, path::PathBuf};

use shapla_core::dataset::{self, DATASET_VERSION};

use crate::model::AppState;

/// Export portable CSV tables and a checksummed manifest.
pub fn write(state: &AppState) -> Result<PathBuf, String> {
    let dir = state.data_dir.join("dataset").join(DATASET_VERSION);
    fs::create_dir_all(&dir).map_err(|e| format!("create dataset dir: {}", e))?;

    let prices = dataset::index_prices_csv(&state.data.indices);
    let snapshot = dataset::snapshot_prices_csv(&state.data.instruments);
    let macro_csv = dataset::macro_csv(&state.data.macro_series);
    let manifest = dataset::manifest(
        chrono::Utc::now().to_rfc3339(),
        state.data.as_of.clone(),
        state.data.schema,
        &[
            ("index_prices.csv", &prices),
            ("snapshot_prices.csv", &snapshot),
            ("macro.csv", &macro_csv),
        ],
    );

    for (name, text) in [
        ("index_prices.csv", prices.as_str()),
        ("snapshot_prices.csv", snapshot.as_str()),
        ("macro.csv", macro_csv.as_str()),
    ] {
        fs::write(dir.join(name), text).map_err(|e| format!("write {}: {}", name, e))?;
    }
    fs::write(dir.join("manifest.json"), dataset::manifest_json(&manifest))
        .map_err(|e| format!("write manifest: {}", e))?;
    Ok(dir)
}
