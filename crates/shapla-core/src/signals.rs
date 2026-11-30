//! Explainable factor signals and cross-sectional Information Coefficient.
//!
//! Signals are hypotheses, not promises. Every function returns `None` when
//! the required history is absent, so a backtest cannot silently invent data.

/// Average ranks (1-based) with ties handled by averaging.
pub fn ranks(values: &[f64]) -> Vec<f64> {
    let n = values.len();
    let mut out = vec![0.0; n];
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&i, &j| {
        values[i]
            .partial_cmp(&values[j])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut i = 0;
    while i < n {
        let mut j = i + 1;
        while j < n && values[order[j]] == values[order[i]] {
            j += 1;
        }
        let avg = (i + j + 1) as f64 / 2.0;
        for k in i..j {
            out[order[k]] = avg;
        }
        i = j;
    }
    out
}

/// Pearson correlation of two equally sized series.
pub fn pearson(a: &[f64], b: &[f64]) -> Option<f64> {
    let n = a.len().min(b.len());
    if n < 3 {
        return None;
    }
    let ma: f64 = a[..n].iter().sum::<f64>() / n as f64;
    let mb: f64 = b[..n].iter().sum::<f64>() / n as f64;
    let mut cov = 0.0;
    let mut va = 0.0;
    let mut vb = 0.0;
    for i in 0..n {
        let da = a[i] - ma;
        let db = b[i] - mb;
        cov += da * db;
        va += da * da;
        vb += db * db;
    }
    if va <= 0.0 || vb <= 0.0 {
        return None;
    }
    Some(cov / (va.sqrt() * vb.sqrt()))
}

/// Spearman rank correlation between a signal and forward returns.
pub fn information_coefficient(signals: &[f64], forward_returns: &[f64]) -> Option<f64> {
    if signals.len() != forward_returns.len() {
        return None;
    }
    let a = ranks(signals);
    let b = ranks(forward_returns);
    pearson(&a, &b)
}

/// Cross-sectional momentum: return from `lookback` periods ago to `skip`
/// periods ago (the most recent month is skipped to avoid short-term reversal).
pub fn momentum(prices: &[f64], lookback: usize, skip: usize) -> Option<f64> {
    if skip >= lookback || prices.len() <= lookback {
        return None;
    }
    let last = prices.len() - 1;
    let start = prices[last - lookback];
    let end = prices[last - skip];
    if start <= 0.0 || end <= 0.0 {
        return None;
    }
    Some(end / start - 1.0)
}

/// Short-term reversal signal: negative of the mean return over the last
/// `window` sessions. In circuit-constrained markets the sign is expected to
/// be negative (over-reaction mean-reverts).
pub fn short_term_reversal(returns: &[f64], window: usize) -> Option<f64> {
    if window == 0 || returns.len() < window {
        return None;
    }
    let tail = &returns[returns.len() - window..];
    Some(-(tail.iter().sum::<f64>() / window as f64))
}

/// Low-volatility factor: inverse of annualised volatility (higher = calmer).
pub fn low_volatility(returns: &[f64], window: usize, periods_per_year: f64) -> Option<f64> {
    if window < 2 || returns.len() < window {
        return None;
    }
    let tail = &returns[returns.len() - window..];
    let m: f64 = tail.iter().sum::<f64>() / window as f64;
    let var: f64 = tail.iter().map(|r| (r - m).powi(2)).sum::<f64>() / (window - 1) as f64;
    let sd = (var * periods_per_year).sqrt();
    if sd <= 0.0 {
        return None;
    }
    Some(1.0 / sd)
}

/// Z-score normalisation across a cross-section (population stdev).
pub fn cross_sectional_zscores(values: &[f64]) -> Vec<f64> {
    if values.is_empty() {
        return vec![];
    }
    let m: f64 = values.iter().sum::<f64>() / values.len() as f64;
    let var: f64 = values.iter().map(|v| (v - m).powi(2)).sum::<f64>() / values.len() as f64;
    if var <= 0.0 {
        return vec![0.0; values.len()];
    }
    let sd = var.sqrt();
    values.iter().map(|v| (v - m) / sd).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn average_ranks_with_ties() {
        assert_eq!(ranks(&[30.0, 10.0, 10.0, 20.0]), vec![4.0, 1.5, 1.5, 3.0]);
    }

    #[test]
    fn ic_detects_monotone_signal() {
        let sig = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        let fwd = vec![0.01, 0.02, 0.03, 0.04, 0.05];
        let ic = information_coefficient(&sig, &fwd).unwrap();
        assert!((ic - 1.0).abs() < 1e-12);
        let reversed: Vec<f64> = fwd.iter().rev().copied().collect();
        assert!(information_coefficient(&sig, &reversed).unwrap() < -0.99);
        assert!(information_coefficient(&sig, &fwd[..3]).is_none());
    }

    #[test]
    fn future_data_cannot_change_past_signals() {
        let mut p: Vec<f64> = (0..140).map(|i| 100.0 + i as f64 * 0.1).collect();
        let base = momentum(&p, 126, 21).unwrap();
        // Skipped recent sessions are invisible to the momentum signal.
        for v in p.iter_mut().skip(119) {
            *v += 1000.0;
        }
        assert_eq!(momentum(&p, 126, 21), Some(base));

        let mut r: Vec<f64> = (0..60).map(|i| (i % 5) as f64 * 0.001 - 0.002).collect();
        let rev = short_term_reversal(&r, 5).unwrap();
        let lv = low_volatility(&r, 20, 252.0).unwrap();
        // Returns before the lookback window are invisible.
        for v in r.iter_mut().take(39) {
            *v += 5.0;
        }
        assert_eq!(short_term_reversal(&r, 5), Some(rev));
        assert_eq!(low_volatility(&r, 20, 252.0), Some(lv));
    }

    #[test]
    fn factors_need_real_history() {
        let p: Vec<f64> = (0..140).map(|i| 100.0 + i as f64).collect();
        assert!(momentum(&p, 126, 21).unwrap() > 0.0);
        assert!(momentum(&p, 5, 5).is_none());
        assert!(short_term_reversal(&[0.01, 0.02], 5).is_none());
        assert_eq!(short_term_reversal(&[0.01, 0.02], 2), Some(-0.015));
        let flat = vec![0.0; 60];
        assert!(low_volatility(&flat, 60, 252.0).is_none());
    }
}
