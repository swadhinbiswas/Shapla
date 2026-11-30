//! Overfitting controls: walk-forward splits, purging, bootstrap and
//! sensitivity testing. All routines are deterministic given a seed.

/// A single walk-forward fold: train on `[train_start, train_end)`, test on
/// `[test_start, test_end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fold {
    pub train_start: usize,
    pub train_end: usize,
    pub test_start: usize,
    pub test_end: usize,
}

/// Build expanding walk-forward folds over `n` observations.
///
/// Purging is applied by trimming `embargo` bars from the end of each training
/// window so overlapping forward labels cannot leak into training.
pub fn walk_forward(
    n: usize,
    initial_train: usize,
    test_size: usize,
    step: usize,
    embargo: usize,
) -> Vec<Fold> {
    if initial_train == 0 || test_size == 0 || step == 0 {
        return vec![];
    }
    let mut folds = Vec::new();
    let mut train_end = initial_train;
    while train_end + test_size <= n {
        let train_trim = train_end.saturating_sub(embargo);
        let test_start = train_end;
        let test_end = test_start + test_size;
        folds.push(Fold {
            train_start: 0,
            train_end: train_trim,
            test_start,
            test_end,
        });
        if test_end + step > n {
            break;
        }
        train_end += step;
    }
    folds
}

/// Deterministic xorshift64+ RNG for reproducible bootstrap draws.
fn next_rand(state: &mut u64) -> u64 {
    let mut x = *state;
    x ^= x >> 12;
    x ^= x << 25;
    x ^= x >> 27;
    *state = x;
    x.wrapping_mul(0x2545_F491_4F6C_DD1D)
}

/// Percentile of a sorted slice by linear interpolation.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let pos = p * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    if lo == hi {
        return sorted[lo];
    }
    sorted[lo] * (hi as f64 - pos) + sorted[hi] * (pos - lo as f64)
}

/// Bootstrap confidence interval of the mean, reproducible from `seed`.
pub fn bootstrap_ci(
    values: &[f64],
    n_boot: usize,
    seed: u64,
    confidence: f64,
) -> Option<(f64, f64)> {
    if values.is_empty() || n_boot == 0 || !(0.0..1.0).contains(&confidence) {
        return None;
    }
    let mut state = seed | 1;
    let n = values.len();
    let mut means = Vec::with_capacity(n_boot);
    for _ in 0..n_boot {
        let mut sum = 0.0;
        for _ in 0..n {
            let idx = (next_rand(&mut state) as usize) % n;
            sum += values[idx];
        }
        means.push(sum / n as f64);
    }
    means.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let alpha = (1.0 - confidence) / 2.0;
    Some((percentile(&means, alpha), percentile(&means, 1.0 - alpha)))
}

/// Apply deterministic fee/slippage multipliers to a return series and return
/// the resulting net means. Used for cost-stability sensitivity tests.
pub fn cost_sensitivity(
    returns: &[f64],
    cost_per_trade: f64,
    multipliers: &[f64],
) -> Vec<(f64, f64)> {
    multipliers
        .iter()
        .map(|m| {
            let net: Vec<f64> = returns.iter().map(|r| r - cost_per_trade * m).collect();
            let avg = if net.is_empty() {
                0.0
            } else {
                net.iter().sum::<f64>() / net.len() as f64
            };
            (*m, avg)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walk_forward_never_leaks() {
        let folds = walk_forward(100, 40, 10, 10, 3);
        assert!(!folds.is_empty());
        for f in &folds {
            assert!(f.train_end <= f.test_start);
            assert!(f.test_end <= 100);
        }
        // Embargo trims the training set.
        assert_eq!(folds[0].train_end, 37);
        assert_eq!(folds[0].test_start, 40);
    }

    #[test]
    fn bootstrap_is_reproducible() {
        let v = vec![0.01, -0.02, 0.03, 0.0, 0.015, -0.005];
        let a = bootstrap_ci(&v, 200, 42, 0.95).unwrap();
        let b = bootstrap_ci(&v, 200, 42, 0.95).unwrap();
        assert_eq!(a, b);
        assert!(a.0 <= a.1);
    }

    #[test]
    fn cost_sensitivity_is_monotone() {
        let r = vec![0.05, 0.02, 0.03, -0.01];
        let s = cost_sensitivity(&r, 0.01, &[1.0, 2.0, 4.0]);
        assert!(s[0].1 > s[1].1 && s[1].1 > s[2].1);
    }
}
