pub mod bb;
pub mod docs;
pub mod json_apis;
pub mod misc;

use crate::provider::Provider;

pub fn registry() -> Vec<Box<dyn Provider>> {
    vec![
        Box::new(bb::BbFx),
        Box::new(json_apis::WorldBank),
        Box::new(json_apis::ImfDataMapper),
        Box::new(json_apis::Fred),
        Box::new(json_apis::Usgs),
        Box::new(json_apis::OpenMeteo),
        Box::new(docs::bpdb()),
        Box::new(docs::ffwc()),
        Box::new(docs::dam()),
        Box::new(misc::NewsRss),
        Box::new(misc::ExchangeGuard("dse")),
        Box::new(misc::ExchangeGuard("cse")),
    ]
}
