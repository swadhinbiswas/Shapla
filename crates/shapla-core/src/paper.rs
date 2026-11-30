//! Tamper-evident paper-trading signal ledger.
//!
//! A record is sealed with SHA-256 over its canonical bytes and also carries
//! the previous record's hash, forming a hash chain. A date can be recorded
//! once; changing an old signal invalidates every later seal. This is a
//! research record, never an order-routing or trading system.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// One signal emitted by a pre-registered, long-only strategy.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PaperSignal {
    pub symbol: String,
    /// Composite cross-sectional alpha score, 0..100.
    pub score: f64,
    pub price: f64,
    pub change_pct: f64,
    pub turnover: f64,
    /// Why the signal is eligible (e.g. "liquidity_filter:top_decile").
    pub reason: String,
}

/// A dated daily record. `hash` seals this record; `prev_hash` links it to the
/// previous day, so rewriting history breaks the chain.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct PaperDay {
    /// Date the signal was generated and sealed (YYYY-MM-DD).
    pub date: String,
    /// Exchange trade timestamp behind the signal — exposes delayed feeds.
    #[serde(default)]
    pub data_as_of: String,
    /// UTC generation timestamp.
    pub generated_at: String,
    /// Rule regime identifier in force when the signal was generated.
    pub regime: String,
    pub signals: Vec<PaperSignal>,
    pub prev_hash: String,
    pub hash: String,
}

/// Deterministic byte representation used for hashing. Float formatting is
/// fixed so the same record always produces the same seal.
pub fn canonical_bytes(day: &PaperDay) -> Vec<u8> {
    let mut out = String::new();
    out.push_str(&format!(
        "{}\n{}\n{}\n{}\n",
        day.date, day.generated_at, day.regime, day.prev_hash
    ));
    for s in &day.signals {
        out.push_str(&format!(
            "{}|{:.6}|{:.6}|{:.6}|{:.6}|{}\n",
            s.symbol, s.score, s.price, s.change_pct, s.turnover, s.reason,
        ));
    }
    out.into_bytes()
}

/// Compute the seal for a record.
pub fn seal(day: &PaperDay) -> String {
    let mut h = Sha256::new();
    h.update(canonical_bytes(day));
    format!("{:x}", h.finalize())
}

/// Build and seal a new daily record.
pub fn sealed_day(
    date: String,
    data_as_of: String,
    generated_at: String,
    regime: String,
    signals: Vec<PaperSignal>,
    prev_hash: String,
) -> PaperDay {
    let mut day = PaperDay {
        date,
        data_as_of,
        generated_at,
        regime,
        signals,
        prev_hash,
        hash: String::new(),
    };
    day.hash = seal(&day);
    day
}

/// A record is intact when its own seal matches its content.
pub fn verify_day(day: &PaperDay) -> bool {
    seal(day) == day.hash
}

/// A ledger is intact when every record is sealed and each points to the
/// previous record's hash. The first record must point to the genesis hash.
pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub fn verify_chain(days: &[PaperDay]) -> bool {
    let mut expected_prev = GENESIS.to_string();
    for d in days {
        if !verify_day(d) || d.prev_hash != expected_prev {
            return false;
        }
        expected_prev = d.hash.clone();
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn signal(symbol: &str) -> PaperSignal {
        PaperSignal {
            symbol: symbol.into(),
            score: 71.25,
            price: 123.45,
            change_pct: 2.5,
            turnover: 1_000_000.0,
            reason: "top_decile".into(),
        }
    }

    #[test]
    fn seal_is_deterministic_and_detects_edits() {
        let a = sealed_day(
            "2026-11-29".into(),
            "2026-11-26T15:00:00".into(),
            "2026-11-29T12:00:00Z".into(),
            "r1".into(),
            vec![signal("GP")],
            GENESIS.into(),
        );
        assert!(verify_day(&a));
        assert_eq!(seal(&a), a.hash);
        let mut tampered = a.clone();
        tampered.signals[0].score += 1.0;
        assert!(!verify_day(&tampered));
    }

    #[test]
    fn chain_breaks_when_history_is_rewritten() {
        let a = sealed_day(
            "d1".into(),
            "a1".into(),
            "t1".into(),
            "r1".into(),
            vec![signal("GP")],
            GENESIS.into(),
        );
        let b = sealed_day(
            "d2".into(),
            "a2".into(),
            "t2".into(),
            "r1".into(),
            vec![signal("SQURPHARMA")],
            a.hash.clone(),
        );
        assert!(verify_chain(&[a.clone(), b.clone()]));
        let mut forged = a.clone();
        forged.signals[0].score = 99.0;
        forged.hash = seal(&forged);
        assert!(!verify_chain(&[forged, b]));
    }
}
