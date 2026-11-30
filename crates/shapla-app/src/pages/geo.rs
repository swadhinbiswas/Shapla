use ratatui::{
    layout::{Constraint, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::Paragraph,
    Frame,
};
use shapla_core::GeoLayer;
use shapla_geo::{
    attribution, division_names, division_value, feature_centroid, feature_index, features,
    layer_display, layer_value, project, ramp, upazila_estimate, upazila_value, GeoLevel,
};
use shapla_ui::{draw, panels};

use crate::{model::AppState, view::truncate};

pub fn render(frame: &mut Frame, area: Rect, state: &AppState) {
    let cols = Layout::horizontal([Constraint::Percentage(58), Constraint::Min(34)]).split(area);
    let right = Layout::vertical([Constraint::Min(12), Constraint::Length(15)]).split(cols[1]);
    render_map(frame, cols[0], state);
    render_facts(frame, right[0], state);
    render_layers(frame, right[1], state);
}

fn render_map(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title(
            "GEO · Bangladesh",
            Some((state.geo_level.label(), t.gold)),
            t,
        ),
        state.focused(0),
        t,
    );
    crate::view::record_panel(state, 0, area);
    frame.render_widget(&block, area);
    let inner = block.inner(area);

    let divisions = division_names(&state.data.districts);
    let max_mentions = features(GeoLevel::Division)
        .iter()
        .map(|f| news_mentions(state, &f.name))
        .max()
        .unwrap_or(0)
        .max(1);
    let shapes = match state.geo_level {
        GeoLevel::Division => features(GeoLevel::Division)
            .iter()
            .map(|f| draw::MapShape {
                rings: &f.rings,
                value: derived_division_value(state, &f.name, state.geo_layer, max_mentions),
                centroid: feature_centroid(f),
                selected: divisions
                    .get(state.geo_division_index)
                    .map(|d| d == &f.name)
                    .unwrap_or(false),
                label: Some(short_label(&f.name, 10)),
            })
            .collect::<Vec<_>>(),
        GeoLevel::District if state.data.districts.is_empty() => features(GeoLevel::District)
            .iter()
            .enumerate()
            .map(|(i, f)| draw::MapShape {
                rings: &f.rings,
                value: (news_mentions(state, &f.name) as f64 / max_mentions as f64).min(1.0),
                centroid: feature_centroid(f),
                selected: i == state.geo_index.min(features(GeoLevel::District).len() - 1),
                label: None,
            })
            .collect::<Vec<_>>(),
        GeoLevel::District => state
            .data
            .districts
            .iter()
            .enumerate()
            .filter_map(|(i, d)| {
                let idx = feature_index(GeoLevel::District, &d.name);
                let f = features(GeoLevel::District).get(idx)?;
                Some(draw::MapShape {
                    rings: &f.rings,
                    value: layer_value(d, state.geo_layer),
                    centroid: feature_centroid(f),
                    selected: i == state.geo_index,
                    label: Some(short_label(&d.name, 8)),
                })
            })
            .collect::<Vec<_>>(),
        GeoLevel::Upazila => {
            let parent = state.data.districts.get(state.geo_index);
            if let Some(parent) = parent {
                features(GeoLevel::Upazila)
                    .iter()
                    .enumerate()
                    .filter(|(_, f)| {
                        f.district.as_deref().is_some_and(|d| {
                            shapla_geo::canonical_name(d)
                                == shapla_geo::canonical_name(&parent.name)
                        })
                    })
                    .map(|(global, f)| draw::MapShape {
                        rings: &f.rings,
                        value: upazila_value(parent, &f.name, state.geo_layer),
                        centroid: feature_centroid(f),
                        selected: global == state.geo_upazila_index,
                        label: None,
                    })
                    .collect::<Vec<_>>()
            } else {
                features(GeoLevel::Upazila)
                    .iter()
                    .enumerate()
                    .map(|(i, f)| draw::MapShape {
                        rings: &f.rings,
                        value: 0.5,
                        centroid: feature_centroid(f),
                        selected: i == state.geo_upazila_index,
                        label: None,
                    })
                    .collect::<Vec<_>>()
            }
        }
    };
    draw::choropleth_map(
        frame.buffer_mut(),
        inner,
        &shapes,
        t.gold,
        t.teal,
        t.text,
        state.anim_phase(),
    );

    // Open-Meteo station markers placed at real lat/lon on the same projection.
    let mut seen_cities: Vec<&str> = Vec::new();
    for w in &state.data.weather {
        if seen_cities.contains(&w.location.as_str()) {
            continue;
        }
        seen_cities.push(&w.location);
        if w.lat == 0.0 && w.lon == 0.0 {
            continue;
        }
        let (nx, ny) = project(w.lon, w.lat);
        if !(0.0..=1.0).contains(&nx) || !(0.0..=1.0).contains(&ny) {
            continue;
        }
        let x = inner.x + ((nx * inner.width as f64) as u16).min(inner.width.saturating_sub(4));
        let y = inner.y + ((ny * inner.height as f64) as u16).min(inner.height.saturating_sub(1));
        let (r, g, b) = ramp((w.temp_c / 45.0).clamp(0.0, 1.0));
        let label = format!("{:.0}°", w.temp_c);
        frame.buffer_mut().set_string(
            x,
            y,
            &label,
            Style::default()
                .fg(ratatui::style::Color::Rgb(r, g, b))
                .add_modifier(Modifier::BOLD),
        );
    }

    let legend = Line::from(vec![
        Span::styled("  Layers: ", Style::default().fg(t.muted)),
        Span::styled(
            state
                .visible_layers()
                .iter()
                .map(|l| l.label())
                .collect::<Vec<_>>()
                .join(" · "),
            Style::default().fg(t.teal),
        ),
        Span::styled(
            "   v level · Enter drill · hjkl select",
            Style::default().fg(t.muted),
        ),
    ]);
    frame.render_widget(
        Paragraph::new(legend),
        Rect {
            x: inner.x,
            y: area.bottom().saturating_sub(2),
            width: inner.width,
            height: 1,
        },
    );
}

fn render_facts(frame: &mut Frame, area: Rect, state: &AppState) {
    match state.geo_level {
        GeoLevel::Division => render_division_facts(frame, area, state),
        GeoLevel::District => render_district_facts(frame, area, state),
        GeoLevel::Upazila => render_upazila_facts(frame, area, state),
    }
}

fn render_division_facts(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    if state.data.districts.is_empty() {
        let block = panels::panel(
            panels::title("Boundaries", Some(("HDX · real", t.teal)), t),
            state.focused(1),
            t,
        );
        crate::view::record_panel(state, 1, area);
        frame.render_widget(&block, area);
        let division = features(GeoLevel::Division)
            .get(state.geo_division_index)
            .map(|f| f.name.clone())
            .unwrap_or_else(|| "n/a".into());
        let needle = division.to_ascii_lowercase();
        let top = state
            .data
            .news
            .iter()
            .find(|n| n.headline.to_ascii_lowercase().contains(&needle))
            .map(|n| n.headline.clone())
            .unwrap_or_else(|| "No matching headline in feed".into());
        let mut lines = vec![
            Line::from(Span::styled(
                "8 divisions · 64 districts · 507 upazilas · HDX CC BY-IGO",
                Style::default().fg(t.gold),
            )),
            Line::from(Span::styled(
                format!("Selected: {}", division),
                Style::default().fg(t.teal).add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!("Headline mentions: {}", news_mentions(state, &division)),
                Style::default().fg(t.text),
            )),
            Line::from(Span::styled(
                format!(
                    "Latest signal: {}",
                    truncate(&top, area.width.saturating_sub(4) as usize)
                ),
                Style::default().fg(t.text),
            )),
        ];
        if state.data.weather.is_empty() {
            lines.push(Line::from(Span::styled(
                "Weather: unavailable (SHAPLA_WEATHER=0)",
                Style::default().fg(t.muted),
            )));
        } else {
            let mut seen: Vec<&str> = Vec::new();
            for w in &state.data.weather {
                if seen.contains(&w.location.as_str()) {
                    continue;
                }
                seen.push(&w.location);
                lines.push(Line::from(Span::styled(
                    format!(
                        "{:<11} {:.1}°C  rain {:.1}mm",
                        w.location, w.temp_c, w.precip_mm
                    ),
                    Style::default().fg(t.info),
                )));
            }
            if let Some(temp) = division_weather(state, &division) {
                lines.push(Line::from(Span::styled(
                    format!("{} station: {:.1}°C", division, temp),
                    Style::default().fg(t.teal),
                )));
            }
            lines.push(Line::from(Span::styled(
                "Open-Meteo: free for non-commercial use only.",
                Style::default().fg(t.warning),
            )));
        }
        if !state.data.quakes.is_empty() {
            lines.push(Line::from(Span::styled(
                format!("Regional quakes in feed: {}", state.data.quakes.len()),
                Style::default().fg(t.warning),
            )));
        }
        lines.push(Line::from(Span::styled(
            "Choropleth = derived headline intensity, not official statistics.",
            Style::default().fg(t.warning),
        )));
        lines.push(Line::from(Span::styled(
            "Official district stats require a BBS/HDX attribute feed or --licensed.",
            Style::default().fg(t.muted),
        )));
        frame.render_widget(Paragraph::new(lines), block.inner(area));
        return;
    }
    let divisions = division_names(&state.data.districts);
    let name = divisions
        .get(state.geo_division_index)
        .cloned()
        .unwrap_or_else(|| "n/a".into());
    let members: Vec<_> = state
        .data
        .districts
        .iter()
        .filter(|d| d.division == name)
        .collect();
    let population: f64 = members.iter().map(|d| d.population_m).sum();
    let branches: u32 = members.iter().map(|d| d.branches).sum();
    let plants: u32 = members.iter().map(|d| d.power_plants).sum();
    let block = panels::panel(
        panels::title(&name, Some(("division", t.muted)), t),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let mut lines = vec![
        kv("Districts", members.len().to_string(), t),
        kv("Population", format!("{:.2} M", population), t),
        kv("Bank branches", branches.to_string(), t),
        kv("Power plants", plants.to_string(), t),
        kv(
            "Selected layer",
            format!(
                "{:.0}%",
                division_value(&state.data.districts, &name, state.geo_layer) * 100.0
            ),
            t,
        ),
        Line::from(Span::styled(
            "Enter: drill into first district",
            Style::default().fg(t.gold),
        )),
        Line::from(Span::styled(
            "Unicode names use HDX spellings.",
            Style::default().fg(t.muted),
        )),
    ];
    lines.push(Line::from(Span::styled(
        format!(
            "Districts: {}",
            members
                .iter()
                .take(8)
                .map(|d| d.name.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Style::default().fg(t.teal),
    )));
    frame.render_widget(Paragraph::new(lines), block.inner(area));
}

fn render_upazila_facts(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let feature = features(GeoLevel::Upazila).get(state.geo_upazila_index);
    let Some(feature) = feature else {
        frame.render_widget(Paragraph::new("No upazila data available"), area);
        return;
    };
    let parent_name = feature.district.as_deref().unwrap_or("");
    let parent =
        state.data.districts.iter().find(|d| {
            shapla_geo::canonical_name(&d.name) == shapla_geo::canonical_name(parent_name)
        });
    let block = panels::panel(
        panels::title(&feature.name, Some((parent_name, t.muted)), t),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let mut lines = vec![Line::from(Span::styled(
        if parent.is_some() {
            "Indicative estimates derived from district averages."
        } else {
            "Statistics require a BBS/HDX feed; geometry is real."
        },
        Style::default().fg(t.warning),
    ))];
    if let Some(d) = parent {
        let (population, literacy, poverty) = upazila_estimate(d, &feature.name);
        lines.extend(vec![
            kv("Parent district", d.name.clone(), t),
            kv("Population", format!("{:.2} M", population), t),
            kv("Literacy (est.)", format!("{:.1}%", literacy), t),
            kv("Poverty (est.)", format!("{:.1}%", poverty), t),
            kv(
                "Selected layer",
                format!(
                    "{:.0}%",
                    upazila_value(d, &feature.name, state.geo_layer) * 100.0
                ),
                t,
            ),
            kv("Weather", format!("{:.1}°C", d.temp_c), t),
            kv("Key sectors", d.sectors.clone(), t),
        ]);
    }
    lines.push(Line::from(Span::styled(
        "Enter: linked stocks of parent district · Esc: back to district",
        Style::default().fg(t.gold),
    )));
    frame.render_widget(Paragraph::new(lines), block.inner(area));
}

fn render_district_facts(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let Some(d) = state.data.districts.get(state.geo_index) else {
        frame.render_widget(Paragraph::new("No district data available"), area);
        return;
    };
    let block = panels::panel(
        panels::title(&d.name, Some((d.division.as_str(), t.muted)), t),
        state.focused(1),
        t,
    );
    crate::view::record_panel(state, 1, area);
    frame.render_widget(&block, area);
    let mut lines = vec![
        kv("Population", format!("{:.2} M", d.population_m), t),
        kv("Literacy", format!("{:.1}%", d.literacy), t),
        kv("Poverty", format!("{:.1}%", d.poverty), t),
        kv(
            "Remittance pc",
            format!(
                "৳{}",
                shapla_core::format::integer(d.remittance_pc, state.number_mode)
            ),
            t,
        ),
        kv("Bank branches", d.branches.to_string(), t),
        kv("Power plants", d.power_plants.to_string(), t),
        kv("EPZ / SEZ", d.industrial_zones.to_string(), t),
        kv("Ports", d.ports.to_string(), t),
        kv("Flood risk", format!("{:.0}%", d.flood_risk * 100.0), t),
        kv(
            "Weather",
            format!("{:.1}°C, rain {}%", d.temp_c, d.rain_pct),
            t,
        ),
        kv("Selected layer", layer_display(d, state.geo_layer), t),
        Line::from(Span::styled(
            format!("Key sectors: {}", d.sectors),
            Style::default().fg(t.gold),
        )),
    ];
    let linked = if d.linked_tickers.is_empty() {
        "n/a".to_string()
    } else {
        d.linked_tickers.join(", ")
    };
    lines.push(Line::from(Span::styled(
        format!("Linked stocks: {}", linked),
        Style::default().fg(t.teal),
    )));
    frame.render_widget(Paragraph::new(lines), block.inner(area));
}

fn kv<'a>(key: &'a str, value: String, theme: &shapla_ui::Theme) -> Line<'a> {
    Line::from(vec![
        Span::styled(format!("{:<16}", key), Style::default().fg(theme.muted)),
        Span::styled(value, Style::default().fg(theme.text)),
    ])
}

fn render_layers(frame: &mut Frame, area: Rect, state: &AppState) {
    let t = state.current_theme();
    let block = panels::panel(
        panels::title("Layers", Some(("1–9 toggle", t.muted)), t),
        false,
        t,
    );
    frame.render_widget(&block, area);
    let inner = block.inner(area);
    let mut lines: Vec<Line> = GeoLayer::ALL
        .iter()
        .enumerate()
        .map(|(i, layer)| {
            let on = state.geo_layer_on[i];
            let info = layer.info();
            let age = if state.data.weather.is_empty() && *layer == shapla_core::GeoLayer::Weather {
                10_000
            } else {
                0
            };
            let fresh = layer.freshness(age);
            Line::from(vec![
                Span::styled(format!(" {:>2} ", i + 1), Style::default().fg(t.muted)),
                Span::styled(
                    if on { "[x] " } else { "[ ] " },
                    Style::default().fg(if on { t.teal } else { t.border }),
                ),
                Span::styled(
                    format!("{:<12}", layer.label()),
                    Style::default().fg(if on { t.text } else { t.muted }),
                ),
                Span::styled(
                    format!(" {} · {}", info.as_of, fresh),
                    Style::default().fg(if fresh == "stale" || fresh == "n/a" {
                        t.warning
                    } else {
                        t.muted
                    }),
                ),
            ])
        })
        .collect();
    let active = state.geo_layer.info();
    lines.push(Line::from(Span::styled(
        format!(
            "Active: {} ({}) · {}",
            active.key,
            kind_label(active.kind),
            active.unit
        ),
        Style::default().fg(t.teal).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        format!("Source: {}", active.source),
        Style::default().fg(t.muted),
    )));
    lines.push(Line::from(Span::styled(
        format!("License: {} · {}", active.license, active.note),
        Style::default().fg(t.muted),
    )));
    lines.push(Line::from(Span::styled(
        format!(
            "Boundary: {}",
            crate::view::truncate(attribution(), inner.width.saturating_sub(2) as usize)
        ),
        Style::default().fg(t.muted),
    )));
    let ramp = [
        (0.0, shapla_geo::ramp(0.0)),
        (0.25, shapla_geo::ramp(0.25)),
        (0.5, shapla_geo::ramp(0.5)),
        (0.75, shapla_geo::ramp(0.75)),
        (1.0, shapla_geo::ramp(1.0)),
    ];
    let mut legend = vec![Span::styled("Legend ", Style::default().fg(t.muted))];
    for (_, (r, g, b)) in &ramp {
        legend.push(Span::styled(
            "  ",
            Style::default().bg(ratatui::style::Color::Rgb(*r, *g, *b)),
        ));
    }
    legend.push(Span::styled(
        format!("  {} (0 → 1)", active.unit),
        Style::default().fg(t.muted),
    ));
    lines.push(Line::from(legend));
    lines.push(Line::from(Span::styled(
        "Glyphs: EPZ/SEZ ◆ · ports ⚓ · power ● · quakes ✦ · rain ·",
        Style::default().fg(t.muted),
    )));
    frame.render_widget(Paragraph::new(lines), inner);
}

fn kind_label(k: shapla_core::LayerKind) -> &'static str {
    match k {
        shapla_core::LayerKind::Choropleth => "choropleth",
        shapla_core::LayerKind::Points => "points",
        shapla_core::LayerKind::Lines => "lines",
    }
}

fn short_label(s: &str, max: usize) -> &str {
    if s.chars().count() <= max {
        s
    } else {
        &s[..s.char_indices().nth(max).map(|(i, _)| i).unwrap_or(s.len())]
    }
}

/// Count real headlines mentioning a division or district name.
fn news_mentions(state: &AppState, name: &str) -> usize {
    let needle = name.to_ascii_lowercase();
    state
        .data
        .news
        .iter()
        .filter(|n| n.headline.to_ascii_lowercase().contains(&needle))
        .count()
}

fn division_weather(state: &AppState, division: &str) -> Option<f64> {
    // All 8 divisional centroids are fetched (see hazards.rs CITIES).
    let city = division;
    state
        .data
        .weather
        .iter()
        .find(|w| w.location == city)
        .map(|w| w.temp_c)
}

/// Derived, clearly-labelled layer value when no district statistics feed exists.
fn derived_division_value(
    state: &AppState,
    name: &str,
    layer: GeoLayer,
    max_mentions: usize,
) -> f64 {
    match layer {
        GeoLayer::Weather => division_weather(state, name)
            .map(|t| (t / 45.0).clamp(0.0, 1.0))
            .unwrap_or(0.0),
        GeoLayer::FloodRisk => (state.data.quakes.len() as f64 / 10.0).min(1.0),
        _ => (news_mentions(state, name) as f64 / max_mentions.max(1) as f64).min(1.0),
    }
}
