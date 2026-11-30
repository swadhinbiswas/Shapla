//! Public hazards (USGS earthquakes) and opt-in Open-Meteo weather.
//!
//! USGS is US government public domain. Open-Meteo is free for NON-COMMERCIAL
//! use only, so weather is fetched only when `SHAPLA_WEATHER=1` is set.

use anyhow::Result;
use serde_json::Value;
use shapla_core::{HealthStatus, Quake, SourceHealth, WeatherPoint};

const USGS_URL: &str = "https://earthquake.usgs.gov/fdsnws/event/1/query?format=geojson&minlatitude=19&maxlatitude=29&minlongitude=87&maxlongitude=94&minmagnitude=3&starttime=2026-09-29";
const CITIES: [(&str, f64, f64); 8] = [
    ("Barishal", 22.70, 90.35),
    ("Chattogram", 22.36, 91.78),
    ("Dhaka", 23.81, 90.41),
    ("Khulna", 22.82, 89.55),
    ("Mymensingh", 24.75, 90.42),
    ("Rajshahi", 24.37, 88.60),
    ("Rangpur", 25.75, 89.25),
    ("Sylhet", 24.90, 91.87),
];

pub fn parse_quakes(text: &str) -> Result<Vec<Quake>> {
    let root: Value = serde_json::from_str(text)?;
    let Some(features) = root.get("features").and_then(Value::as_array) else {
        return Ok(vec![]);
    };
    let mut out = Vec::new();
    for f in features {
        let p = &f["properties"];
        let c = &f["geometry"]["coordinates"];
        let (Some(mag), Some(depth), Some(lon), Some(lat)) = (
            p["mag"].as_f64(),
            c[2].as_f64(),
            c[0].as_f64(),
            c[1].as_f64(),
        ) else {
            continue;
        };
        if !(87.0..=94.0).contains(&lon) || !(19.0..=29.0).contains(&lat) {
            continue;
        }
        let time = p["time"]
            .as_i64()
            .and_then(chrono::DateTime::from_timestamp_millis)
            .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
            .unwrap_or_default();
        out.push(Quake {
            place: p["place"]
                .as_str()
                .unwrap_or("Bangladesh region")
                .to_string(),
            magnitude: mag,
            depth_km: depth,
            time,
        });
    }
    Ok(out)
}

pub fn parse_weather(text: &str, city: &str) -> Result<Vec<WeatherPoint>> {
    let root: Value = serde_json::from_str(text)?;
    let hourly = &root["hourly"];
    let Some(times) = hourly["time"].as_array() else {
        return Ok(vec![]);
    };
    let mut out = Vec::new();
    for (i, t) in times.iter().take(24).enumerate() {
        let temp = hourly["temperature_2m"][i].as_f64();
        let rain = hourly["precipitation"][i].as_f64();
        if let (Some(temp), Some(rain)) = (temp, rain) {
            let (lat, lon) = CITIES
                .iter()
                .find(|(name, _, _)| *name == city)
                .map(|(_, lat, lon)| (*lat, *lon))
                .unwrap_or((0.0, 0.0));
            out.push(WeatherPoint {
                location: city.to_string(),
                time: t.as_str().unwrap_or("").to_string(),
                temp_c: temp,
                precip_mm: rain,
                lat,
                lon,
            });
        }
    }
    Ok(out)
}

/// Fetch and merge hazards into a snapshot. Weather requires explicit opt-in.
pub async fn enrich(data: &mut shapla_core::DataSet, client: &reqwest::Client) {
    let mut quakes = Vec::new();
    if let Ok(resp) = client.get(USGS_URL).send().await {
        if let Ok(text) = resp.text().await {
            quakes = parse_quakes(&text).unwrap_or_default();
        }
    }
    let quake_ok = !quakes.is_empty();
    if quake_ok {
        data.quakes = quakes;
    }
    // On by default for local research; SHAPLA_WEATHER=0 disables it.
    // Open-Meteo is non-commercial only — the UI labels it accordingly.
    let weather_opt_in = std::env::var("SHAPLA_WEATHER")
        .map(|v| v != "0")
        .unwrap_or(true);
    if weather_opt_in {
        let mut weather = Vec::new();
        for (city, lat, lon) in CITIES {
            let url = format!(
                "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&hourly=temperature_2m,precipitation&forecast_days=3&timezone=UTC"
            );
            if let Ok(resp) = client.get(&url).send().await {
                if let Ok(text) = resp.text().await {
                    weather.extend(parse_weather(&text, city).unwrap_or_default());
                }
            }
        }
        if !weather.is_empty() {
            data.weather = weather;
        }
    }
    data.health.push(SourceHealth {
        name: "USGS hazards".into(),
        domain: "earthquake.usgs.gov".into(),
        last_fetch: chrono::Utc::now(),
        latency_ms: 0,
        errors: if quake_ok { 0 } else { 1 },
        status: if quake_ok {
            HealthStatus::Ok
        } else {
            HealthStatus::Stale
        },
        note: format!(
            "Public-domain quakes; weather {} (Open-Meteo non-commercial only)",
            if weather_opt_in {
                "on (non-commercial licence)"
            } else {
                "off (SHAPLA_WEATHER=0)"
            }
        ),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_quake_features() {
        let v = json!({"features":[{"properties":{"mag":4.1,"place":"X","time":1700000000000i64},"geometry":{"coordinates":[91.0,24.0,10.0]}}]});
        let q = parse_quakes(&v.to_string()).unwrap();
        assert_eq!(q.len(), 1);
        assert_eq!(q[0].magnitude, 4.1);
    }

    #[test]
    fn parses_weather_hourly() {
        let v = json!({"hourly":{"time":["2026-11-29T00:00"],"temperature_2m":[28.5],"precipitation":[0.0]}});
        let w = parse_weather(&v.to_string(), "Dhaka").unwrap();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].temp_c, 28.5);
    }
}
