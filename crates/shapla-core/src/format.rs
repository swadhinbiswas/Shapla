//! Bangladesh-specific number and money formatting.
//!
//! Large numbers use the South-Asian grouping (lakh / crore). A global toggle
//! switches to international grouping; callers pass the mode explicitly.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberMode {
    Indian,
    International,
}

/// Group digits from the right: a 3-digit final group, then `size`-digit groups.
fn group_from_right(digits: &str, size: usize) -> String {
    let n = digits.len();
    if n <= 3 {
        return digits.to_string();
    }
    let mut groups: Vec<&str> = Vec::new();
    let mut end = n;
    let mut first = true;
    while end > 0 {
        let take = if first { 3 } else { size };
        let start = end.saturating_sub(take);
        groups.push(&digits[start..end]);
        end = start;
        first = false;
    }
    groups.reverse();
    groups.join(",")
}

/// Group an integer string in the Indian system: 1,00,00,000.
fn group_indian(digits: &str) -> String {
    group_from_right(digits, 2)
}

/// Group an integer string in the international system: 10,000,000.
fn group_international(digits: &str) -> String {
    group_from_right(digits, 3)
}

pub fn integer(value: f64, mode: NumberMode) -> String {
    let negative = value < 0.0;
    let digits = format!("{:.0}", value.abs());
    let grouped = match mode {
        NumberMode::Indian => group_indian(&digits),
        NumberMode::International => group_international(&digits),
    };
    if negative {
        format!("-{}", grouped)
    } else {
        grouped
    }
}

pub fn decimal(value: f64, places: usize, mode: NumberMode) -> String {
    if !value.is_finite() {
        return "n/a".into();
    }
    let negative = value < 0.0;
    let factor = 10f64.powi(places.min(12) as i32);
    // Round before splitting so values like 1.999 become 2.00, not 1.100.
    let rounded = (value.abs() * factor).round();
    let whole = (rounded / factor).floor();
    let fraction = (rounded - whole * factor) as u64;
    let mut s = integer(whole, mode);
    if places > 0 {
        s.push('.');
        s.push_str(&format!("{:0width$}", fraction, width = places));
    }
    if negative {
        format!("-{}", s)
    } else {
        s
    }
}

pub fn bdt(value: f64, mode: NumberMode) -> String {
    format!("৳{}", decimal(value, 2, mode))
}

pub fn bdt_int(value: f64, mode: NumberMode) -> String {
    format!("৳{}", integer(value, mode))
}

pub fn crore(value: f64, mode: NumberMode) -> String {
    if mode == NumberMode::Indian {
        if value >= 1e7 {
            format!("৳{} Cr", decimal(value / 1e7, 2, mode))
        } else if value >= 1e5 {
            format!("৳{} L", decimal(value / 1e5, 2, mode))
        } else {
            bdt_int(value, mode)
        }
    } else if value >= 1e9 {
        format!("৳{}B", decimal(value / 1e9, 2, mode))
    } else if value >= 1e6 {
        format!("৳{}M", decimal(value / 1e6, 2, mode))
    } else {
        bdt_int(value, mode)
    }
}

pub fn signed(v: f64, places: usize) -> String {
    if v > 0.0 {
        format!("+{:.*}", places, v)
    } else {
        format!("{:.*}", places, v)
    }
}

/// Percentage with a direction glyph, so colour is never the only signal.
pub fn pct_symbol(v: f64, places: usize) -> String {
    let symbol = if v > 0.0 {
        "▲"
    } else if v < 0.0 {
        "▼"
    } else {
        "─"
    };
    format!("{} {:.*}%", symbol, places, v.abs())
}

/// Truncate by character count (unicode-safe), appending an ellipsis.
pub fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_string()
    } else {
        s.chars().take(max.saturating_sub(1)).collect::<String>() + "…"
    }
}

pub fn compact_f(v: f64) -> String {
    let a = v.abs();
    if a >= 1e9 {
        format!("{:.2}B", v / 1e9)
    } else if a >= 1e6 {
        format!("{:.2}M", v / 1e6)
    } else if a >= 1e3 {
        format!("{:.1}K", v / 1e3)
    } else {
        format!("{:.2}", v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[allow(clippy::inconsistent_digit_grouping)]
    fn indian_grouping() {
        assert_eq!(integer(1_00_000.0, NumberMode::Indian), "1,00,000");
        assert_eq!(integer(1_00_00_000.0, NumberMode::Indian), "1,00,00,000");
        assert_eq!(integer(1_234_567.0, NumberMode::International), "1,234,567");
    }
    #[test]
    fn rounding_carries() {
        assert_eq!(decimal(1.999, 2, NumberMode::Indian), "2.00");
        assert_eq!(decimal(-1.999, 2, NumberMode::Indian), "-2.00");
        assert_eq!(decimal(0.995, 2, NumberMode::Indian), "1.00");
        assert_eq!(decimal(f64::NAN, 2, NumberMode::Indian), "n/a");
    }

    #[test]
    fn glyphs() {
        assert!(pct_symbol(1.2, 2).starts_with('▲'));
        assert!(pct_symbol(-1.2, 2).starts_with('▼'));
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;

    #[test]
    fn formatting_never_panics_on_finite_values() {
        let mut state = 12345u64;
        for _ in 0..2000 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let v = (state as f64 / u64::MAX as f64 - 0.5) * 1e14;
            for places in [0usize, 2, 4] {
                let s = decimal(v, places, NumberMode::Indian);
                assert!(!s.contains(",,"), "{}", s);
                assert!(!s.contains(".."), "{}", s);
                let s2 = decimal(v, places, NumberMode::International);
                assert!(!s2.contains(",,"), "{}", s2);
            }
        }
    }
}
