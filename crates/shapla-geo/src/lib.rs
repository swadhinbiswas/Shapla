//! Geography helpers for the GEO page.
//!
//! Boundaries are real, simplified admin polygons from HDX COD-AB Bangladesh
//! (CC BY-IGO), embedded as JSON. They are rasterised with braille subpixels in
//! `shapla-ui`. GADM was rejected as a source because its licence forbids
//! redistribution.

use std::sync::OnceLock;

use serde::Deserialize;
use shapla_core::{District, GeoLayer};

pub const LON_MIN: f64 = 88.0;
pub const LON_MAX: f64 = 92.9;
pub const LAT_MIN: f64 = 20.5;
pub const LAT_MAX: f64 = 26.7;

const GEO_ASSET: &str = include_str!("../../../assets/geo/bgd_admin_simplified.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GeoLevel {
    Division,
    District,
    Upazila,
}

impl GeoLevel {
    pub const ALL: [GeoLevel; 3] = [GeoLevel::Division, GeoLevel::District, GeoLevel::Upazila];

    pub fn label(self) -> &'static str {
        match self {
            GeoLevel::Division => "Division",
            GeoLevel::District => "District",
            GeoLevel::Upazila => "Upazila",
        }
    }
    pub fn toggle(self) -> Self {
        let i = Self::ALL.iter().position(|l| *l == self).unwrap_or(0);
        Self::ALL[(i + 1) % Self::ALL.len()]
    }

    /// Step one level back toward the country view.
    pub fn toggle_prev(self) -> Self {
        let i = Self::ALL.iter().position(|l| *l == self).unwrap_or(0);
        Self::ALL[(i + Self::ALL.len() - 1) % Self::ALL.len()]
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct GeoFeature {
    pub name: String,
    #[serde(default)]
    pub division: Option<String>,
    #[serde(default)]
    pub district: Option<String>,
    #[serde(default)]
    pub c: Option<[f64; 2]>,
    pub rings: Vec<Vec<[f64; 2]>>,
}

#[derive(Debug, Deserialize)]
struct GeoAsset {
    attribution: String,
    divisions: Vec<GeoFeature>,
    districts: Vec<GeoFeature>,
    #[serde(default)]
    upazilas: Vec<GeoFeature>,
}

static ASSET: OnceLock<GeoAsset> = OnceLock::new();

fn asset() -> &'static GeoAsset {
    ASSET.get_or_init(|| {
        serde_json::from_str(GEO_ASSET).expect("embedded boundary asset is valid JSON")
    })
}

pub fn attribution() -> &'static str {
    &asset().attribution
}

/// English/Bangla aliases used for headline matching and search.
pub fn division_aliases(name: &str) -> &'static [&'static str] {
    match name {
        "Barishal" => &["Barishal", "Barisal", "বরিশাল"],
        "Chattogram" => &["Chattogram", "Chittagong", "চট্টগ্রাম"],
        "Dhaka" => &["Dhaka", "Dacca", "ঢাকা"],
        "Khulna" => &["Khulna", "খুলনা"],
        "Mymensingh" => &["Mymensingh", "ময়মনসিংহ"],
        "Rajshahi" => &["Rajshahi", "রাজশাহী"],
        "Rangpur" => &["Rangpur", "রংপুর"],
        "Sylhet" => &["Sylhet", "Sylet", "সিলেট"],
        _ => &[""],
    }
}

/// HDX uses a few different English spellings from our district reference list.
pub fn canonical_name(name: &str) -> String {
    match name.trim() {
        "Chapainababganj" => "Chapai Nawabganj".into(),
        "Jashore" => "Jessore".into(),
        "Netrakona" => "Netrokona".into(),
        other => other.to_string(),
    }
}

pub fn features(level: GeoLevel) -> &'static [GeoFeature] {
    match level {
        GeoLevel::Division => &asset().divisions,
        GeoLevel::District => &asset().districts,
        GeoLevel::Upazila => &asset().upazilas,
    }
}

/// Index of a feature matching `name`, falling back to 0.
pub fn feature_index(level: GeoLevel, name: &str) -> usize {
    let target = canonical_name(name);
    features(level)
        .iter()
        .position(|f| canonical_name(&f.name) == target)
        .unwrap_or(0)
}

/// Normalised centroid from the source data, or the bounding-box centre.
pub fn feature_centroid(feature: &GeoFeature) -> (f64, f64) {
    if let Some([x, y]) = feature.c {
        return (x, y);
    }
    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for ring in &feature.rings {
        for [x, y] in ring {
            min_x = min_x.min(*x);
            max_x = max_x.max(*x);
            min_y = min_y.min(*y);
            max_y = max_y.max(*y);
        }
    }
    ((min_x + max_x) / 2.0, (min_y + max_y) / 2.0)
}

/// Project a geographic coordinate to normalised map space (x right, y down).
pub fn project(lon: f64, lat: f64) -> (f64, f64) {
    let x = (lon - LON_MIN) / (LON_MAX - LON_MIN);
    let y = (LAT_MAX - lat) / (LAT_MAX - LAT_MIN);
    (x.clamp(0.0, 1.0), y.clamp(0.0, 1.0))
}

/// Backwards-compatible single-polygon helper: the largest real ring for a
/// district. New code should use `features()` directly.
pub fn district_polygon(d: &District) -> Vec<(f64, f64)> {
    let feature = features(GeoLevel::District).get(feature_index(GeoLevel::District, &d.name));
    let ring = feature
        .and_then(|f| f.rings.iter().max_by_key(|r| r.len()))
        .cloned()
        .unwrap_or_default();
    ring.into_iter().map(|[x, y]| (x, y)).collect()
}

/// True when a point in normalised space falls inside the polygon.
pub fn point_in_polygon(x: f64, y: f64, poly: &[(f64, f64)]) -> bool {
    let mut inside = false;
    let mut j = poly.len().saturating_sub(1);
    for i in 0..poly.len() {
        let (xi, yi) = poly[i];
        let (xj, yj) = poly[j];
        if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
            inside = !inside;
        }
        j = i;
    }
    inside
}

/// Allocation-free hit test over every ring (hot path for braille rasterisation).
pub fn point_in_rings(x: f64, y: f64, rings: &[Vec<[f64; 2]>]) -> bool {
    rings.iter().any(|ring| {
        let n = ring.len();
        if n < 3 {
            return false;
        }
        let mut inside = false;
        let mut j = n - 1;
        for i in 0..n {
            let (xi, yi) = (ring[i][0], ring[i][1]);
            let (xj, yj) = (ring[j][0], ring[j][1]);
            if ((yi > y) != (yj > y)) && (x < (xj - xi) * (y - yi) / (yj - yi) + xi) {
                inside = !inside;
            }
            j = i;
        }
        inside
    })
}

/// Layer value for a district, normalised to 0..=1 for colour ramp purposes.
pub fn layer_value(d: &District, layer: GeoLayer) -> f64 {
    match layer {
        GeoLayer::Population => (d.population_m / 14.0).min(1.0),
        GeoLayer::Remittance => (d.remittance_pc / 70_000.0).min(1.0),
        GeoLayer::Literacy => ((d.literacy - 45.0) / 45.0).clamp(0.0, 1.0),
        GeoLayer::Poverty => (d.poverty / 50.0).min(1.0),
        GeoLayer::Industrial => (d.industrial_zones as f64 / 8.0).min(1.0),
        GeoLayer::Ports => d.ports as f64,
        GeoLayer::Power => (d.power_plants as f64 / 7.0).min(1.0),
        GeoLayer::FloodRisk => d.flood_risk.clamp(0.0, 1.0),
        GeoLayer::Weather => ((d.temp_c - 22.0) / 14.0).clamp(0.0, 1.0),
    }
}

/// Unique division names, in first-appearance order.
pub fn division_names(districts: &[District]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for d in districts {
        if !out.iter().any(|n| n == &d.division) {
            out.push(d.division.clone());
        }
    }
    out
}

/// Mean layer value of all districts in a division.
pub fn division_value(districts: &[District], division: &str, layer: GeoLayer) -> f64 {
    let values: Vec<f64> = districts
        .iter()
        .filter(|d| d.division == division)
        .map(|d| layer_value(d, layer))
        .collect();
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

/// Upazilas belonging to a district (HDX spellings canonicalised).
pub fn upazilas_of(district_name: &str) -> Vec<&'static GeoFeature> {
    let target = canonical_name(district_name);
    features(GeoLevel::Upazila)
        .iter()
        .filter(|f| {
            f.district
                .as_deref()
                .is_some_and(|d| canonical_name(d) == target)
        })
        .collect()
}

fn name_factor(name: &str) -> f64 {
    let hash = name
        .bytes()
        .fold(2166136261u32, |h, b| h.wrapping_mul(16777619) ^ b as u32);
    0.85 + (hash % 1000) as f64 / 1000.0 * 0.30
}

/// Indicative upazila layer value derived from the parent district. These are
/// estimates, not published upazila-level statistics; the UI labels them as such.
pub fn upazila_value(d: &District, upazila_name: &str, layer: GeoLayer) -> f64 {
    (layer_value(d, layer) * name_factor(upazila_name)).clamp(0.0, 1.0)
}

/// Indicative population/literacy/poverty for an upazila, derived from the
/// parent district and distributed by a stable per-name factor.
pub fn upazila_estimate(d: &District, upazila_name: &str) -> (f64, f64, f64) {
    let count = upazilas_of(&d.name).len().max(1) as f64;
    let factor = name_factor(upazila_name);
    (
        d.population_m / count * factor,
        (d.literacy * factor).clamp(0.0, 100.0),
        (d.poverty / factor).clamp(0.0, 100.0),
    )
}

/// Raw display string for the side panel.
pub fn layer_display(d: &District, layer: GeoLayer) -> String {
    match layer {
        GeoLayer::Population => format!("{:.2}M", d.population_m),
        GeoLayer::Remittance => format!(
            "৳{}",
            shapla_core::format::integer(d.remittance_pc, shapla_core::format::NumberMode::Indian)
        ),
        GeoLayer::Literacy => format!("{:.1}%", d.literacy),
        GeoLayer::Poverty => format!("{:.1}%", d.poverty),
        GeoLayer::Industrial => format!("{} zones", d.industrial_zones),
        GeoLayer::Ports => {
            if d.ports > 0 {
                "Yes".into()
            } else {
                "n/a".into()
            }
        }
        GeoLayer::Power => format!("{} plants", d.power_plants),
        GeoLayer::FloodRisk => format!("{:.0}%", d.flood_risk * 100.0),
        GeoLayer::Weather => format!("{:.1}°C, rain {}%", d.temp_c, d.rain_pct),
    }
}

/// Five-stop teal → gold → red ramp. Returns 24-bit RGB.
pub fn ramp(value: f64) -> (u8, u8, u8) {
    let v = value.clamp(0.0, 1.0);
    let stops: [(f64, (u8, u8, u8)); 5] = [
        (0.00, (47, 191, 143)),
        (0.25, (61, 220, 132)),
        (0.50, (229, 185, 75)),
        (0.75, (242, 169, 59)),
        (1.00, (255, 92, 108)),
    ];
    for pair in stops.windows(2) {
        let (a, ca) = pair[0];
        let (b, cb) = pair[1];
        if v <= b {
            let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
            return (
                lerp(ca.0, cb.0, t),
                lerp(ca.1, cb.1, t),
                lerp(ca.2, cb.2, t),
            );
        }
    }
    (255, 92, 108)
}

fn lerp(a: u8, b: u8, t: f64) -> u8 {
    (a as f64 + (b as f64 - a as f64) * t).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn real_boundaries_are_embedded() {
        assert_eq!(features(GeoLevel::Division).len(), 8);
        assert_eq!(features(GeoLevel::District).len(), 64);
        assert_eq!(features(GeoLevel::Upazila).len(), 507);
        assert!(features(GeoLevel::District)
            .iter()
            .all(|f| !f.rings.is_empty()));
        assert!(features(GeoLevel::Upazila)
            .iter()
            .all(|f| !f.rings.is_empty()));
        assert!(attribution().contains("CC BY-IGO"));
    }

    #[test]
    fn aliases_and_centroids() {
        assert_eq!(canonical_name("Jashore"), "Jessore");
        assert_eq!(
            feature_index(GeoLevel::District, "Netrokona"),
            feature_index(GeoLevel::District, "Netrakona")
        );
        let d = &features(GeoLevel::District)[feature_index(GeoLevel::District, "Dhaka")];
        let (x, y) = feature_centroid(d);
        assert!(x > 0.0 && x < 1.0 && y > 0.0 && y < 1.0);
    }

    #[test]
    fn projection_and_hit_test() {
        let (x, y) = project(90.41, 23.81);
        assert!(x > 0.0 && x < 1.0 && y > 0.0 && y < 1.0);
        let poly = vec![(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)];
        assert!(point_in_polygon(0.5, 0.5, &poly));
        assert!(!point_in_polygon(2.0, 0.5, &poly));
        let rings = vec![poly.into_iter().map(|(x, y)| [x, y]).collect()];
        assert!(point_in_rings(0.5, 0.5, &rings));
        assert!(!point_in_rings(2.0, 0.5, &rings));
    }
    #[test]
    fn division_aliases_cover_barishal_variants() {
        let a = division_aliases("Barishal");
        assert!(a.contains(&"Barishal"));
        assert!(a.contains(&"Barisal"));
        assert!(a.contains(&"বরিশাল"));
        assert!(division_aliases("Rangpur").contains(&"রংপুর"));
    }
}
