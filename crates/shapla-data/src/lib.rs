//! Data providers, offline demo generator, SQLite cache and background workers.

#[cfg(feature = "ai")]
pub mod ai;
pub mod bb;
pub mod cache;
#[cfg(all(
    feature = "dse-live",
    feature = "bb-live",
    feature = "rss",
    feature = "worldbank"
))]
pub mod combined;
#[cfg(feature = "dse-live")]
pub mod dse;
pub mod empty;
#[cfg(feature = "hazards")]
pub mod hazards;
#[cfg(feature = "licensed")]
pub mod licensed;
#[cfg(feature = "live")]
pub mod live;
pub mod mock;
#[cfg(feature = "open")]
pub mod open;
pub mod provider;
pub mod quality;
#[cfg(feature = "remittance")]
pub mod remittance;
#[cfg(feature = "rss")]
pub mod rss;
#[cfg(feature = "worldbank")]
pub mod worldbank;

pub use provider::DataProvider;

/// Small deterministic RNG. No external dependency, no panics on bad seeds.
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 0x9E3779B97F4A7C15 } else { seed },
        }
    }

    pub fn next_u64(&mut self) -> u64 {
        // xorshift64*
        let mut x = self.state;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.state = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }

    pub fn f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.f64() * (hi - lo)
    }

    pub fn usize(&mut self, lo: usize, hi: usize) -> usize {
        if hi <= lo {
            lo
        } else {
            lo + (self.next_u64() as usize) % (hi - lo + 1)
        }
    }
}
