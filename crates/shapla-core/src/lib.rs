//! Domain models, formatting conventions, market calendar and indicators.
//!
//! This crate has no dependency on the UI or on any data source. Everything the
//! rest of the workspace knows about Bangladesh market conventions lives here.

pub mod alerts;
pub mod analytics;
pub mod backtest;
pub mod brief;
pub mod dataset;
pub mod format;
pub mod indicators;
pub mod market;
pub mod models;
pub mod paper;
pub mod quant;
pub mod research;
pub mod research_report;
pub mod risk;
pub mod sentiment;
pub mod signals;
pub mod site;
pub mod validation;

pub use models::*;
