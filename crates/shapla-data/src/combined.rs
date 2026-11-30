//! Default combined real-data provider.
//!
//! DSE supplies prices/indices/movers/breadth, Bangladesh Bank supplies rates,
//! RSS supplies headlines and the World Bank supplies macro/peers. Every source
//! is best-effort: one failing feed does not erase the others.
//!
//! NOTE: DSE's `/api` is disallowed by its robots.txt. This provider is only
//! enabled because the operator explicitly opted in; the UI must keep showing
//! the delayed/unofficial notice.

use anyhow::Result;
use shapla_core::{DataSet, HealthStatus, SourceHealth};

use crate::{
    bb::BbProvider, dse::DseJsonProvider, provider::DataProvider, rss::RssProvider,
    worldbank::WorldBankProvider,
};

pub struct CombinedProvider {
    dse: DseJsonProvider,
    bb: BbProvider,
    rss: RssProvider,
    wb: WorldBankProvider,
}

impl Default for CombinedProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl CombinedProvider {
    pub fn new() -> Self {
        Self {
            dse: DseJsonProvider::new(),
            bb: BbProvider::new(),
            rss: RssProvider::new(),
            wb: WorldBankProvider::new(),
        }
    }

    fn merge_health(target: &mut DataSet, health: Vec<SourceHealth>) {
        for h in health {
            if let Some(existing) = target.health.iter_mut().find(|e| e.name == h.name) {
                *existing = h;
            } else {
                target.health.push(h);
            }
        }
    }
}

impl DataProvider for CombinedProvider {
    fn name(&self) -> &'static str {
        "real://dse+bb+rss+worldbank"
    }

    async fn snapshot(&self) -> Result<DataSet> {
        let mut data = match self.dse.snapshot().await {
            Ok(d) => d,
            Err(_) => crate::empty::empty_snapshot(),
        };
        if let Ok(bb) = self.bb.snapshot().await {
            let health = bb.health.clone();
            if !bb.rates.is_empty() {
                data.rates = bb.rates;
            }
            if !bb.curve.is_empty() {
                data.curve = bb.curve;
                data.tbill_364d = bb.tbill_364d;
            }
            if !bb.calendar.is_empty() {
                data.calendar = bb.calendar;
            }
            Self::merge_health(&mut data, health);
        }
        if let Ok(rss) = self.rss.snapshot().await {
            let health = rss.health.clone();
            if !rss.news.is_empty() {
                data.news = rss.news;
            }
            Self::merge_health(&mut data, health);
        }
        // Derive filings and a forward calendar from real headline text when no
        // dedicated disclosure/event feed exists.
        if data.filings.is_empty() {
            data.filings = data
                .news
                .iter()
                .filter(|n| {
                    let h = n.headline.to_ascii_lowercase();
                    [
                        "psi",
                        "board meeting",
                        "dividend",
                        "record date",
                        "agm",
                        "ipo",
                        "sec",
                    ]
                    .iter()
                    .any(|k| h.contains(k))
                })
                .take(12)
                .cloned()
                .collect();
        }
        if data.calendar.is_empty() {
            data.calendar = data
                .news
                .iter()
                .filter(|n| {
                    let h = n.headline.to_ascii_lowercase();
                    [
                        "record date",
                        "agm",
                        "board meeting",
                        "auction",
                        "ipo",
                        "budget",
                    ]
                    .iter()
                    .any(|k| h.contains(k))
                })
                .take(10)
                .map(|n| {
                    let h = n.headline.to_ascii_lowercase();
                    let kind = if h.contains("record date") {
                        "RECORD"
                    } else if h.contains("agm") {
                        "AGM"
                    } else if h.contains("board") {
                        "PSI"
                    } else if h.contains("auction") {
                        "AUCTION"
                    } else if h.contains("ipo") {
                        "IPO"
                    } else {
                        "FISCAL"
                    };
                    shapla_core::CalendarEvent {
                        date: if n.date.is_empty() {
                            "n/a".into()
                        } else {
                            n.date.clone()
                        },
                        time: n.time.clone(),
                        title: n.headline.clone(),
                        kind: kind.into(),
                    }
                })
                .collect();
        }
        if let Ok(wb) = self.wb.snapshot().await {
            let health = wb.health.clone();
            if !wb.macro_series.is_empty() {
                data.macro_series = wb.macro_series;
            }
            if !wb.peers.is_empty() {
                data.peers = wb.peers;
            }
            Self::merge_health(&mut data, health);
        }
        #[cfg(feature = "remittance")]
        {
            let client = reqwest::Client::builder()
                .user_agent("ShaplaTerminal/0.1 (BB remittance)")
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new());
            crate::remittance::enrich(&mut data, &client).await;
        }

        #[cfg(feature = "hazards")]
        {
            let client = reqwest::Client::builder()
                .user_agent("ShaplaTerminal/0.1 (public hazards)")
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .unwrap_or_else(|_| reqwest::Client::new());
            crate::hazards::enrich(&mut data, &client).await;
        }

        // Drop placeholder rows that are superseded by a real provider row.
        let real_names: Vec<String> = data
            .health
            .iter()
            .filter(|h| matches!(h.status, HealthStatus::Ok))
            .map(|h| h.name.clone())
            .collect();
        data.health.retain(|h| {
            let superseded = (h.name == "DSE prices"
                && real_names.iter().any(|n| n == "DSE live JSON"))
                || (h.name == "Bangladesh Bank"
                    && real_names.iter().any(|n| n == "Bangladesh Bank FX"));
            !superseded
        });
        Ok(data)
    }
}
