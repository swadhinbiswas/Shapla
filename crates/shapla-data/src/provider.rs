//! The single trait every data backend implements.
//!
//! Scrapers, licensed feeds and the offline demo all look identical to the UI.
//! The UI only ever receives an immutable [`DataSet`].

use shapla_core::DataSet;

#[allow(async_fn_in_trait)]
pub trait DataProvider {
    /// Human name shown on the Sources & Health page.
    fn name(&self) -> &'static str;
    /// Produce a complete, consistent snapshot.
    async fn snapshot(&self) -> anyhow::Result<DataSet>;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Stub;
    impl DataProvider for Stub {
        fn name(&self) -> &'static str {
            "stub"
        }
        async fn snapshot(&self) -> anyhow::Result<DataSet> {
            Err(anyhow::anyhow!("not implemented"))
        }
    }

    #[test]
    fn trait_is_usable() {
        let s = Stub;
        assert_eq!(s.name(), "stub");
    }
}
