//! Technical indicators. All functions take and return plain `f64` series and
//! return empty vectors when the input is too short, never panicking.

pub fn sma(values: &[f64], period: usize) -> Vec<f64> {
    if period == 0 || values.len() < period {
        return vec![];
    }
    let mut out = Vec::with_capacity(values.len() - period + 1);
    let mut sum: f64 = values.iter().take(period).sum();
    out.push(sum / period as f64);
    for i in period..values.len() {
        sum += values[i] - values[i - period];
        out.push(sum / period as f64);
    }
    out
}

pub fn ema(values: &[f64], period: usize) -> Vec<f64> {
    if period == 0 || values.is_empty() {
        return vec![];
    }
    let k = 2.0 / (period as f64 + 1.0);
    let mut out = Vec::with_capacity(values.len());
    let mut prev = values[0];
    for (i, v) in values.iter().enumerate() {
        prev = if i == 0 {
            *v
        } else {
            *v * k + prev * (1.0 - k)
        };
        out.push(prev);
    }
    out
}

pub fn rsi(values: &[f64], period: usize) -> Vec<f64> {
    if values.len() <= period || period == 0 {
        return vec![];
    }
    let mut gains = 0.0;
    let mut losses = 0.0;
    for i in 1..=period {
        let d = values[i] - values[i - 1];
        if d > 0.0 {
            gains += d
        } else {
            losses -= d
        }
    }
    let mut avg_gain = gains / period as f64;
    let mut avg_loss = losses / period as f64;
    let mut out = vec![rsi_value(avg_gain, avg_loss)];
    for i in (period + 1)..values.len() {
        let d = values[i] - values[i - 1];
        let g = if d > 0.0 { d } else { 0.0 };
        let l = if d < 0.0 { -d } else { 0.0 };
        avg_gain = (avg_gain * (period - 1) as f64 + g) / period as f64;
        avg_loss = (avg_loss * (period - 1) as f64 + l) / period as f64;
        out.push(rsi_value(avg_gain, avg_loss));
    }
    out
}

fn rsi_value(avg_gain: f64, avg_loss: f64) -> f64 {
    if avg_loss == 0.0 {
        100.0
    } else {
        100.0 - 100.0 / (1.0 + avg_gain / avg_loss)
    }
}

pub struct Macd {
    pub macd: Vec<f64>,
    pub signal: Vec<f64>,
    pub histogram: Vec<f64>,
}

pub fn macd(values: &[f64], fast: usize, slow: usize, signal: usize) -> Macd {
    let fast_line = ema(values, fast);
    let slow_line = ema(values, slow);
    let start = slow_line.len().saturating_sub(fast_line.len());
    let macd: Vec<f64> = fast_line
        .iter()
        .zip(slow_line.iter().skip(start))
        .map(|(f, s)| f - s)
        .collect();
    let signal_line = ema(&macd, signal);
    let shift = macd.len().saturating_sub(signal_line.len());
    let histogram = signal_line
        .iter()
        .zip(macd.iter().skip(shift))
        .map(|(s, m)| m - s)
        .collect();
    Macd {
        macd,
        signal: signal_line,
        histogram,
    }
}

pub struct Bollinger {
    pub upper: Vec<f64>,
    pub middle: Vec<f64>,
    pub lower: Vec<f64>,
}

pub fn bollinger(values: &[f64], period: usize, stddev_mult: f64) -> Bollinger {
    let middle = sma(values, period);
    let mut upper = Vec::with_capacity(middle.len());
    let mut lower = Vec::with_capacity(middle.len());
    for (i, m) in middle.iter().enumerate() {
        let window = &values[i..i + period];
        let mean = window.iter().sum::<f64>() / period as f64;
        let variance = window.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / period as f64;
        let sd = variance.sqrt() * stddev_mult;
        upper.push(m + sd);
        lower.push(m - sd);
    }
    Bollinger {
        upper,
        middle,
        lower,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sma_and_rsi() {
        let v = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        assert_eq!(sma(&v, 3), vec![2.0, 3.0, 4.0, 5.0]);
        assert_eq!(rsi(&v, 3).len(), 3);
        assert!(bollinger(&v, 3, 2.0).upper.len() == 4);
    }
}

#[cfg(test)]
mod property_tests {
    use super::*;

    #[test]
    fn indicators_never_panic_on_random_series() {
        let mut state = 99u64;
        for len in [0usize, 1, 2, 5, 40, 200] {
            let mut series = Vec::with_capacity(len);
            for _ in 0..len {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                series.push((state % 1000) as f64 / 100.0 + 1.0);
            }
            for period in [0usize, 1, 3, 20, 500] {
                let _ = sma(&series, period);
                let _ = ema(&series, period);
                let _ = rsi(&series, period);
                let _ = macd(&series, period.max(1), period.max(2), period.max(1));
                let _ = bollinger(&series, period, 2.0);
            }
        }
    }
}
