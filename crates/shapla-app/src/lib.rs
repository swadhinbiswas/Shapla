//! Shapla application library: state, key handling, rendering and exports.
//!
//! The `shapla-app` binary uses these modules; examples and tests can reuse
//! the same renderer without duplicating layout code.

pub mod dataset_io;
pub mod export;
pub mod model;
pub mod once;
pub mod pages;
pub mod paper;
pub mod site_io;
pub mod update;
pub mod view;
