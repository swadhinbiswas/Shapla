//! Polite fetcher: robots.txt enforced, one request at a time per host, conditional GETs,
//! exponential back-off, descriptive User-Agent.

use crate::store::Store;
use anyhow::{anyhow, bail, Result};
use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use texting_robots::Robot;
use tokio::sync::Mutex;

pub const USER_AGENT: &str = "bdterm/0.1 (research terminal; set a contact email here)";

pub struct Fetched {
    pub status: u16,
    pub bytes: Vec<u8>,
    pub content_type: Option<String>,
    pub not_modified: bool,
}

pub struct Fetcher {
    client: reqwest::Client,
    store: Store,
    robots: Mutex<HashMap<String, Option<Arc<Robot>>>>,
    hosts: Mutex<HashMap<String, Arc<Mutex<Instant>>>>,
    min_gap: Duration,
}

impl Fetcher {
    pub fn new(store: Store) -> Result<Self> {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(60))
            .build()?;
        Ok(Self {
            client,
            store,
            robots: Mutex::new(HashMap::new()),
            hosts: Mutex::new(HashMap::new()),
            min_gap: Duration::from_millis(1500),
        })
    }

    async fn robots_for(&self, u: &url::Url) -> Result<Option<Arc<Robot>>> {
        let host = u.host_str().ok_or_else(|| anyhow!("no host"))?.to_string();
        let key = format!("{}://{}", u.scheme(), host);
        let mut map = self.robots.lock().await;
        if let Some(r) = map.get(&key) {
            return Ok(r.clone());
        }
        let robots_url = format!("{key}/robots.txt");
        let resp = self.client.get(&robots_url).send().await;
        let parsed = match resp {
            Ok(r) if r.status().is_success() => {
                let b = r.bytes().await?;
                Some(Arc::new(Robot::new(USER_AGENT, &b).map_err(|e| anyhow!("robots parse: {e}"))?))
            }
            Ok(r) if r.status().as_u16() == 404 => None, // no robots.txt: allowed
            Ok(r) => bail!("robots.txt for {key} returned {}: refusing to fetch", r.status()),
            Err(e) => bail!("robots.txt for {key} unreachable ({e}): refusing to fetch"),
        };
        map.insert(key, parsed.clone());
        Ok(parsed)
    }

    pub async fn get(&self, url: &str, headers: &[(&str, &str)], conditional: bool) -> Result<Fetched> {
        let u = url::Url::parse(url)?;
        if let Some(r) = self.robots_for(&u).await? {
            if !r.allowed(url) {
                bail!("robots.txt disallows {url}: not fetching");
            }
        }
        // one request at a time per host + minimum gap
        let host = u.host_str().unwrap_or("").to_string();
        let gate = {
            let mut h = self.hosts.lock().await;
            h.entry(host).or_insert_with(|| Arc::new(Mutex::new(Instant::now() - Duration::from_secs(60)))).clone()
        };
        let mut last = gate.lock().await;

        let mut delay = Duration::from_secs(2);
        for attempt in 0..4 {
            let since = last.elapsed();
            if since < self.min_gap {
                tokio::time::sleep(self.min_gap - since).await;
            }
            let mut req = self.client.get(url);
            for (k, v) in headers {
                req = req.header(*k, *v);
            }
            if conditional {
                if let Some((etag, lm)) = self.store.cache_get(url) {
                    if let Some(e) = etag { req = req.header("If-None-Match", e); }
                    if let Some(l) = lm { req = req.header("If-Modified-Since", l); }
                }
            }
            let res = req.send().await;
            *last = Instant::now();
            match res {
                Ok(r) => {
                    let status = r.status().as_u16();
                    if status == 304 {
                        return Ok(Fetched { status, bytes: vec![], content_type: None, not_modified: true });
                    }
                    if status == 429 || status >= 500 {
                        if attempt == 3 { bail!("HTTP {status} from {url}"); }
                        tokio::time::sleep(delay).await;
                        delay *= 2;
                        continue;
                    }
                    if !r.status().is_success() {
                        bail!("HTTP {status} from {url}");
                    }
                    let etag = r.headers().get("etag").and_then(|v| v.to_str().ok()).map(String::from);
                    let lm = r.headers().get("last-modified").and_then(|v| v.to_str().ok()).map(String::from);
                    let ct = r.headers().get("content-type").and_then(|v| v.to_str().ok()).map(String::from);
                    let bytes = r.bytes().await?.to_vec();
                    if etag.is_some() || lm.is_some() {
                        self.store.cache_put(url, etag.as_deref(), lm.as_deref());
                    }
                    return Ok(Fetched { status, bytes, content_type: ct, not_modified: false });
                }
                Err(e) => {
                    if attempt == 3 { return Err(e.into()); }
                    tokio::time::sleep(delay).await;
                    delay *= 2;
                }
            }
        }
        bail!("unreachable")
    }
}
