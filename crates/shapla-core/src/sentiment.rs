//! Small, deterministic lexicon sentiment score for headlines.
//!
//! This is not an LLM. It is transparent, offline and auditable: useful as a
//! first-pass signal, never as a trading decision. Scores are in -1.0..=1.0.

/// Words and phrases associated with a positive market reading.
const BULLISH: &[&str] = &[
    "approve",
    "approves",
    "approval",
    "growth",
    "gain",
    "gains",
    "rally",
    "record",
    "beats",
    "recovery",
    "recover",
    "eases",
    "easing",
    "inflow",
    "surplus",
    "boost",
    "strong",
    "expands",
    "expansion",
    "outperform",
    "upgrade",
    "profit",
    "dividend",
    "bonus",
    "win",
    "wins",
    "awarded",
    "optimistic",
    "higher",
    "rise",
    "rises",
    "rising",
];

/// Words and phrases associated with a negative market reading.
const BULLISH_EXTRA: &[&str] = &[
    "record",
    "records",
    "surplus",
    "stabilise",
    "stabilize",
    "recovery",
    "relief",
    "wage",
    "hike",
    "commit",
    "commits",
    "offers",
    "opens",
    "wins",
    "orders",
];

const BEARISH_EXTRA: &[&str] = &[
    "shortage",
    "crisis",
    "deficit",
    "evading",
    "assault",
    "snag",
    "skips",
    "unrest",
    "halt",
    "hold",
    "loss",
    "decline",
    "weakens",
    "worsen",
    "probe",
    "tariff",
    "toxic",
    "blackmoney",
    "tax abuse",
];

const BEARISH: &[&str] = &[
    "fall",
    "falls",
    "decline",
    "drops",
    "loss",
    "losses",
    "warning",
    "halt",
    "halted",
    "slash",
    "deficit",
    "default",
    "probe",
    "fraud",
    "weak",
    "slump",
    "downgrade",
    "reject",
    "rejected",
    "delay",
    "delayed",
    "risk",
    "widen",
    "widens",
    "lower",
    "cuts",
    "cut",
    "sell-off",
    "surge",
    "spike",
    "tight",
    "crisis",
    "ban",
];

/// Phrase rules applied before the word lexicon, because the same word can
/// flip meaning ("inflation eases" is positive, "rate cut" is positive, but
/// "profit cut" is negative).
const PHRASES: &[(&str, f64)] = &[
    ("inflation eases", 0.55),
    ("inflation rises", -0.55),
    ("inflation surges", -0.65),
    ("rate cut", 0.45),
    ("rate hike", -0.45),
    ("circuit breaker", -0.45),
    ("record high", 0.6),
    ("record low", -0.6),
    ("board meeting", 0.0),
    ("not investment advice", 0.0),
];

/// Score a headline. Empty or purely neutral text scores 0.0.
pub fn score(headline: &str) -> f64 {
    let text = headline.to_ascii_lowercase();
    for (phrase, value) in PHRASES {
        if text.contains(phrase) {
            return *value;
        }
    }
    let words: Vec<&str> = text
        .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
        .filter(|w| !w.is_empty())
        .collect();
    let mut raw: f64 = 0.0;
    for word in &words {
        if BULLISH.iter().chain(BULLISH_EXTRA).any(|w| w == word) {
            raw += 1.0;
        }
        if BEARISH.iter().chain(BEARISH_EXTRA).any(|w| w == word) {
            raw -= 1.0;
        }
    }
    if raw == 0.0 {
        return 0.0;
    }
    // Saturate gently: a single signal is modest, several are strong.
    (raw / 2.0).tanh()
}

pub fn label(score: f64) -> &'static str {
    if score >= 0.25 {
        "positive"
    } else if score <= -0.25 {
        "negative"
    } else {
        "neutral"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direction_and_neutrality() {
        assert!(score("BSEC approves IPO of green energy firm") > 0.0);
        assert!(score("Inflation eases to 8.9%, BB data shows") > 0.0);
        assert!(score("Inflation surges to 12% amid supply shock") < 0.0);
        assert!(score("Circuit breaker hit in 12 scripts") < 0.0);
        assert_eq!(score("Board meeting on quarterly dividend"), 0.0);
    }

    #[test]
    fn handles_empty_and_unicode() {
        assert_eq!(score(""), 0.0);
        let _ = score("সংবাদ");
        let _ = score("\u{1F4C8} growth");
        assert!(score("growth") <= 1.0);
    }

    #[test]
    fn bounded() {
        let s = score("growth growth gains record beats recovery rally approval");
        assert!(s > 0.0 && s <= 1.0);
        assert_eq!(label(0.5), "positive");
        assert_eq!(label(-0.5), "negative");
        assert_eq!(label(0.0), "neutral");
    }
}
