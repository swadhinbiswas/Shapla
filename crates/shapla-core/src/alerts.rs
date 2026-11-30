//! Declarative alert rules evaluated against a `DataSet`.
//!
//! Syntax: `index:DSEX > 5500`, `rate:USD/BDT < 121`, `price:GP > 250`,
//! `circuit:any`. Conditions are deliberately tiny and easy to audit.

use crate::{Alert, DataSet};

#[derive(Clone, Debug, PartialEq)]
pub enum AlertRule {
    IndexAbove(String, f64),
    IndexBelow(String, f64),
    RateAbove(String, f64),
    RateBelow(String, f64),
    PriceAbove(String, f64),
    PriceBelow(String, f64),
    CircuitAny,
    DisclosureAny,
}

pub fn parse(condition: &str) -> Result<AlertRule, String> {
    let condition = condition.trim();
    if condition.eq_ignore_ascii_case("circuit:any") {
        return Ok(AlertRule::CircuitAny);
    }
    if condition.eq_ignore_ascii_case("disclosure:any") || condition.eq_ignore_ascii_case("psi:any")
    {
        return Ok(AlertRule::DisclosureAny);
    }
    let op = if condition.contains('>') {
        ">"
    } else if condition.contains('<') {
        "<"
    } else {
        return Err("missing comparison operator".into());
    };
    let (lhs, rhs) = condition.split_once(op).ok_or("malformed condition")?;
    let threshold = rhs
        .trim()
        .parse::<f64>()
        .map_err(|_| "threshold is not a number")?;
    if !threshold.is_finite() {
        return Err("threshold must be finite".into());
    }
    let lhs = lhs.trim();
    if lhs == "circuit:any" {
        return Ok(AlertRule::CircuitAny);
    }
    let (kind, key) = lhs.split_once(':').ok_or("expected kind:key")?;
    let key = key.trim().to_ascii_uppercase();
    let above = op == ">";
    Ok(match kind.trim().to_ascii_lowercase().as_str() {
        "index" if above => AlertRule::IndexAbove(key, threshold),
        "index" => AlertRule::IndexBelow(key, threshold),
        "rate" if above => AlertRule::RateAbove(key, threshold),
        "rate" => AlertRule::RateBelow(key, threshold),
        "price" | "ltp" if above => AlertRule::PriceAbove(key, threshold),
        "price" | "ltp" => AlertRule::PriceBelow(key, threshold),
        other => return Err(format!("unknown alert kind: {}", other)),
    })
}

pub fn evaluate(rule: &AlertRule, data: &DataSet) -> bool {
    match rule {
        AlertRule::IndexAbove(k, v) => data.indices.iter().any(|i| &i.symbol == k && i.value > *v),
        AlertRule::IndexBelow(k, v) => data.indices.iter().any(|i| &i.symbol == k && i.value < *v),
        AlertRule::RateAbove(k, v) => data.rates.iter().any(|r| &r.name == k && r.value > *v),
        AlertRule::RateBelow(k, v) => data.rates.iter().any(|r| &r.name == k && r.value < *v),
        AlertRule::PriceAbove(k, v) => data
            .instruments
            .iter()
            .any(|q| &q.symbol == k && q.price > *v),
        AlertRule::PriceBelow(k, v) => data
            .instruments
            .iter()
            .any(|q| &q.symbol == k && q.price < *v),
        // The mock feed marks large absolute moves as circuit-hit candidates.
        AlertRule::CircuitAny => data.instruments.iter().any(|q| q.change_pct.abs() >= 9.5),
        AlertRule::DisclosureAny => data
            .filings
            .iter()
            .any(|n| n.important || n.tags.iter().any(|t| t == "PSI")),
    }
}

pub fn display(rule: &AlertRule) -> String {
    match rule {
        AlertRule::IndexAbove(k, v) => format!("index:{} > {}", k, v),
        AlertRule::IndexBelow(k, v) => format!("index:{} < {}", k, v),
        AlertRule::RateAbove(k, v) => format!("rate:{} > {}", k, v),
        AlertRule::RateBelow(k, v) => format!("rate:{} < {}", k, v),
        AlertRule::PriceAbove(k, v) => format!("price:{} > {}", k, v),
        AlertRule::PriceBelow(k, v) => format!("price:{} < {}", k, v),
        AlertRule::CircuitAny => "circuit:any".into(),
        AlertRule::DisclosureAny => "disclosure:any".into(),
    }
}

/// Flip `triggered` to true on newly-firing enabled rules and return messages
/// for each. Rules that are already triggered are not repeated.
pub fn check_all(alerts: &mut [Alert], data: &DataSet) -> Vec<String> {
    let mut fired = Vec::new();
    for alert in alerts.iter_mut() {
        if !alert.enabled {
            continue;
        }
        if let Ok(rule) = parse(&alert.condition) {
            let active = evaluate(&rule, data);
            if active && !alert.triggered {
                alert.triggered = true;
                fired.push(format!("ALERT: {}", alert.label));
            } else if !active && alert.triggered {
                // Auto-clear so a later crossing fires again instead of staying stale.
                alert.triggered = false;
            }
        }
    }
    fired
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DataSet;

    fn sample() -> DataSet {
        let mut d = crate::DataSet {
            schema: 2,
            indices: vec![],
            instruments: vec![],
            candles: vec![],
            sectors: vec![],
            rates: vec![],
            curve: vec![],
            macro_series: vec![],
            news: vec![],
            filings: vec![],
            calendar: vec![],
            districts: vec![],
            holdings: vec![],
            health: vec![],
            tick: 0,
            live_prices: false,
            ai_summary: None,
            peers: vec![],
            movers: vec![],
            breadth: None,
            session_phase: None,
            session_date: None,
            market_cap_bdt: 0.0,
            earnings_yield: None,
            tbill_364d: None,
            turnover_history: vec![],
            depth: vec![],
            corporate_actions: vec![],
            quakes: vec![],
            weather: vec![],
            as_of: None,
            total_trades: 0,
            total_volume: 0.0,
            daily_adv: vec![],
            daily_dec: vec![],
            listed_count: 0,
            prev_session: None,
            next_session: None,
            trading_day: None,
        };
        d.indices.push(crate::IndexQuote {
            symbol: "DSEX".into(),
            name: "DSEX".into(),
            value: 5600.0,
            change_pct: 0.4,
            turnover: 1e9,
            history: vec![],
            history_dates: vec![],
            source: "test".into(),
        });
        d.rates.push(crate::Rate {
            name: "USD/BDT".into(),
            value: 124.0,
            change: 0.0,
            unit: "BDT".into(),
            history: vec![],
            source: "test".into(),
        });
        d
    }

    #[test]
    fn parses_and_evaluates() {
        let data = sample();
        assert!(evaluate(&parse("index:DSEX > 5500").unwrap(), &data));
        assert!(!evaluate(&parse("index:DSEX < 5500").unwrap(), &data));
        assert!(evaluate(&parse("rate:USD/BDT > 123").unwrap(), &data));
        assert!(parse("circuit:any").unwrap() == AlertRule::CircuitAny);
        assert!(parse("garbage").is_err());
    }

    #[test]
    fn malformed_conditions_are_errors_not_panics() {
        for text in [
            "",
            ":",
            ">>",
            "index:",
            "index:X > abc",
            "unknown:X > 1",
            "price:X < NaN",
            "circuit:any extra",
        ] {
            assert!(parse(text).is_err() || text.starts_with("circuit:any"));
        }
    }

    #[test]
    fn alerts_auto_clear_and_can_refire() {
        let mut data = sample();
        let mut alerts = vec![Alert {
            label: "DSEX high".into(),
            condition: "index:DSEX > 5500".into(),
            enabled: true,
            triggered: false,
        }];
        assert_eq!(check_all(&mut alerts, &data).len(), 1);
        data.indices[0].value = 5000.0;
        assert!(check_all(&mut alerts, &data).is_empty());
        assert!(!alerts[0].triggered);
        data.indices[0].value = 5600.0;
        assert_eq!(check_all(&mut alerts, &data).len(), 1);
    }

    #[test]
    fn disclosure_rule_watches_filings() {
        let mut data = sample();
        assert!(!evaluate(&parse("disclosure:any").unwrap(), &data));
        data.filings.push(crate::NewsItem {
            date: String::new(),
            time: "11:30".into(),
            source: "DSE".into(),
            headline: "PSI: board meeting".into(),
            tags: vec!["PSI".into()],
            sentiment: 0.0,
            important: true,
            summary: None,
        });
        assert!(evaluate(&parse("disclosure:any").unwrap(), &data));
    }

    #[test]
    fn fires_once() {
        let data = sample();
        let mut alerts = vec![Alert {
            label: "DSEX high".into(),
            condition: "index:DSEX > 5500".into(),
            enabled: true,
            triggered: false,
        }];
        assert_eq!(check_all(&mut alerts, &data).len(), 1);
        assert!(check_all(&mut alerts, &data).is_empty());
    }
}
