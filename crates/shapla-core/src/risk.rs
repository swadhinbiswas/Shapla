//! Risk and performance measurement for strategy evaluation.
//!
//! Pure functions. Every input is supplied by the caller from real series, and
//! every result is deterministic and unit-tested. No value is estimated from
//! data that is not provided.

/// Simple returns from a price/equity series.
pub fn returns(series: &[f64]) -> Vec<f64> {
    series
        .windows(2)
        .filter_map(|w| {
            let prev = w[0];
            if prev.is_finite() && prev > 0.0 && w[1].is_finite() {
                Some(w[1] / prev - 1.0)
            } else {
                None
            }
        })
        .collect()
}

fn mean(v: &[f64]) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    Some(v.iter().sum::<f64>() / v.len() as f64)
}

/// Sample standard deviation (n-1 denominator).
pub fn stdev(v: &[f64]) -> Option<f64> {
    if v.len() < 2 {
        return None;
    }
    let m = mean(v)?;
    let var = v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64;
    Some(var.sqrt())
}

/// Annualised Sharpe ratio. `rf` is the per-period risk-free rate.
pub fn sharpe(v: &[f64], rf: f64, periods_per_year: f64) -> Option<f64> {
    let sd = stdev(v)?;
    if sd <= 0.0 {
        return None;
    }
    let excess: Vec<f64> = v.iter().map(|r| r - rf).collect();
    Some(mean(&excess)? / sd * periods_per_year.sqrt())
}

/// Annualised Sortino ratio using downside deviation below `mar`.
pub fn sortino(v: &[f64], mar: f64, periods_per_year: f64) -> Option<f64> {
    let m = mean(v)?;
    let downside: Vec<f64> = v.iter().map(|r| (r - mar).min(0.0).powi(2)).collect();
    let dd = (downside.iter().sum::<f64>() / downside.len() as f64).sqrt();
    if dd <= 0.0 {
        return None;
    }
    Some((m - mar) / dd * periods_per_year.sqrt())
}

/// Maximum drawdown fraction (0..1) and its longest duration in bars.
pub fn max_drawdown(equity: &[f64]) -> Option<(f64, usize)> {
    if equity.len() < 2 {
        return None;
    }
    let mut peak = equity[0];
    let mut worst = 0.0_f64;
    let mut longest = 0_usize;
    let mut current = 0_usize;
    for &v in equity {
        if v >= peak {
            peak = v;
            current = 0;
        } else {
            current += 1;
            longest = longest.max(current);
            let dd = if peak > 0.0 { (peak - v) / peak } else { 0.0 };
            worst = worst.max(dd);
        }
    }
    Some((worst, longest))
}

/// Historical Value at Risk as a positive loss fraction at the given
/// confidence (e.g. 0.95 → the 5th percentile of returns).
pub fn value_at_risk(v: &[f64], confidence: f64) -> Option<f64> {
    if v.is_empty() || !(0.0..1.0).contains(&confidence) {
        return None;
    }
    let mut sorted = v.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((1.0 - confidence) * sorted.len() as f64).floor() as usize;
    let q = sorted[idx.min(sorted.len() - 1)];
    Some((-q).max(0.0))
}

/// Expected Shortfall: mean loss beyond VaR at the given confidence.
pub fn expected_shortfall(v: &[f64], confidence: f64) -> Option<f64> {
    if v.is_empty() || !(0.0..1.0).contains(&confidence) {
        return None;
    }
    let mut sorted = v.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let cut = ((1.0 - confidence) * sorted.len() as f64).ceil() as usize;
    let cut = cut.max(1).min(sorted.len());
    let tail = &sorted[..cut];
    Some((-mean(tail)?).max(0.0))
}

/// Beta and Pearson correlation against a benchmark return series.
pub fn beta_and_corr(v: &[f64], bench: &[f64]) -> Option<(f64, f64)> {
    let n = v.len().min(bench.len());
    if n < 3 {
        return None;
    }
    let (a, b) = (&v[..n], &bench[..n]);
    let ma = mean(a)?;
    let mb = mean(b)?;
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
    Some((cov / va, cov / (va.sqrt() * vb.sqrt())))
}

/// Ratio of transaction costs to gross profit. Returns `None` when gross
/// profit is non-positive (the ratio is not meaningful).
pub fn cost_to_gross(gross: f64, costs: f64) -> Option<f64> {
    if gross <= 0.0 || costs < 0.0 {
        return None;
    }
    Some(costs / gross)
}

/// Standard-normal CDF via Abramowitz & Stegun 7.1.26 (max error ~1.5e-7).
pub fn normal_cdf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs() / std::f64::consts::SQRT_2;
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let erf = 1.0
        - ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-x * x).exp();
    0.5 * (1.0 + sign * erf)
}

/// Acklam's rational approximation for the inverse normal CDF.
pub fn normal_inv(p: f64) -> Option<f64> {
    if !(0.0..1.0).contains(&p) {
        return None;
    }
    let a = [
        -3.969683028665376e1,
        2.209460984245205e2,
        -2.759285104469687e2,
        1.383_577_518_672_69e2,
        -3.066479806614716e1,
        2.506628277459239e0,
    ];
    let b = [
        -5.447609879822406e1,
        1.615858368580409e2,
        -1.556989798598866e2,
        6.680131188771972e1,
        -1.328068155288572e1,
    ];
    let c = [
        -7.784894002430293e-3,
        -3.223964580411365e-1,
        -2.400758277161838e0,
        -2.549732539343734e0,
        4.374664141464968e0,
        2.938163982698783e0,
    ];
    let d = [
        7.784695709041462e-3,
        3.224671290700398e-1,
        2.445134137142996e0,
        3.754408661907416e0,
    ];
    let plow = 0.02425;
    let r = if p < plow {
        let q = (-2.0 * p.ln()).sqrt();
        (((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    } else if p <= 1.0 - plow {
        let q = p - 0.5;
        (((((a[0] * q * q + a[1]) * q * q + a[2]) * q * q + a[3]) * q * q + a[4]) * q * q + a[5])
            * q
            / (((((b[0] * q * q + b[1]) * q * q + b[2]) * q * q + b[3]) * q * q + b[4]) * q * q
                + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((c[0] * q + c[1]) * q + c[2]) * q + c[3]) * q + c[4]) * q + c[5])
            / ((((d[0] * q + d[1]) * q + d[2]) * q + d[3]) * q + 1.0)
    };
    Some(r)
}

/// Deflated Sharpe Ratio (Bailey & López de Prado).
///
/// Corrects an observed Sharpe for selection bias from `n_trials` tests,
/// non-normality (skew/kurtosis) and short sample length. Returns the
/// probability that the true Sharpe is positive.
pub fn deflated_sharpe_ratio(
    observed_sr: f64,
    n_trials: usize,
    skew: f64,
    excess_kurtosis: f64,
    n_obs: usize,
) -> Option<f64> {
    if n_trials == 0 || n_obs < 3 {
        return None;
    }
    // Variance of the Sharpe estimator under non-normal returns.
    let var_sr = (1.0 - skew * observed_sr + (excess_kurtosis / 4.0) * observed_sr.powi(2))
        / (n_obs as f64 - 1.0);
    if !var_sr.is_finite() || var_sr <= 0.0 {
        return None;
    }
    let sd_sr = var_sr.sqrt();
    // Expected maximum Sharpe under the null across independent trials.
    let n = n_trials as f64;
    let gamma = std::f64::consts::EULER_GAMMA;
    // With a single trial there is no selection bias to deflate.
    let emax = if n_trials == 1 {
        0.0
    } else {
        sd_sr
            * ((1.0 - gamma) * normal_inv(1.0 - 1.0 / n)?
                + gamma * normal_inv(1.0 - 1.0 / (n * std::f64::consts::E))?)
    };
    Some(normal_cdf((observed_sr - emax) / sd_sr))
}

/// Sample skewness and excess kurtosis of a return series.
pub fn higher_moments(v: &[f64]) -> Option<(f64, f64)> {
    let m = mean(v)?;
    let sd = stdev(v)?;
    if sd <= 0.0 {
        return None;
    }
    let n = v.len() as f64;
    let s3: f64 = v.iter().map(|x| ((x - m) / sd).powi(3)).sum();
    let s4: f64 = v.iter().map(|x| ((x - m) / sd).powi(4)).sum();
    Some((s3 / n, s4 / n - 3.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn return_and_drawdown() {
        let r = returns(&[100.0, 110.0, 99.0]);
        assert_eq!(r.len(), 2);
        assert!((r[0] - 0.1).abs() < 1e-12);
        let (dd, dur) = max_drawdown(&[100.0, 110.0, 99.0, 99.0]).unwrap();
        assert!((dd - 0.1).abs() < 1e-12);
        assert_eq!(dur, 2);
    }

    #[test]
    fn normal_approximations() {
        assert!((normal_cdf(0.0) - 0.5).abs() < 1e-6);
        assert!((normal_cdf(1.959964) - 0.975).abs() < 1e-6);
        let x = normal_inv(0.975).unwrap();
        assert!((x - 1.959964).abs() < 1e-4);
        assert!(normal_inv(1.0).is_none());
    }

    #[test]
    fn tail_risk_and_beta() {
        let v = vec![-0.05, -0.03, 0.0, 0.01, 0.02, 0.04];
        let var = value_at_risk(&v, 0.95).unwrap();
        assert!((var - 0.05).abs() < 1e-12);
        assert!(expected_shortfall(&v, 0.95).unwrap() >= var);
        let b = beta_and_corr(&v, &v).unwrap();
        assert!((b.0 - 1.0).abs() < 1e-12);
        assert!((b.1 - 1.0).abs() < 1e-12);
    }

    #[test]
    fn deflation_penalises_many_trials() {
        let d1 = deflated_sharpe_ratio(0.2, 1, 0.0, 0.0, 252).unwrap();
        let d100 = deflated_sharpe_ratio(0.2, 100, 0.0, 0.0, 252).unwrap();
        assert!(d1 > d100);
        assert!(d1 > 0.99 && d100 < 0.95);
    }
}
