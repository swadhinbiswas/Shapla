//! Pre-registered research programme and provenance verification.
//!
//! Every experiment is registered with a dated hypothesis and a SHA-256
//! fingerprint. If the hypothesis text is edited after registration, the
//! fingerprint no longer matches and the experiment is flagged as tampered.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::sync::OnceLock;

const REGISTRY: &str = include_str!("../../../experiments/registry.yaml");

#[derive(Clone, Debug, Deserialize)]
pub struct Experiment {
    pub id: String,
    pub registered: String,
    pub title: String,
    pub hypothesis: String,
    pub fingerprint: String,
    pub primary_metric: String,
    pub params: String,
    pub status: String,
    pub trials: u32,
}

#[derive(Debug, Deserialize)]
struct Registry {
    experiments: Vec<Experiment>,
}

static EXPERIMENTS: OnceLock<Vec<Experiment>> = OnceLock::new();

pub fn experiments() -> &'static [Experiment] {
    EXPERIMENTS.get_or_init(|| {
        serde_yaml::from_str::<Registry>(REGISTRY)
            .map(|r| r.experiments)
            .unwrap_or_default()
    })
}

/// Recompute the SHA-256 fingerprint of an experiment's registered text.
pub fn fingerprint(hypothesis: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(hypothesis.as_bytes());
    format!("{:x}", hasher.finalize())
}

/// An experiment is intact only when its stored fingerprint matches its text.
pub fn is_intact(e: &Experiment) -> bool {
    fingerprint(&e.hypothesis) == e.fingerprint
}

/// Total number of trials declared across the programme. This is the input to
/// the Deflated Sharpe Ratio: searching more hypotheses raises the bar.
pub fn total_trials() -> usize {
    experiments().iter().map(|e| e.trials.max(1) as usize).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_loads_and_is_intact() {
        let list = experiments();
        assert_eq!(list.len(), 5);
        assert!(list.iter().all(is_intact));
        assert_eq!(total_trials(), 5);
    }

    #[test]
    fn editing_a_hypothesis_invalidates_it() {
        let mut e = experiments()[0].clone();
        assert!(is_intact(&e));
        e.hypothesis.push_str(" and more");
        assert!(!is_intact(&e));
    }
}
