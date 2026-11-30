//! Custom widgets rasterised directly into the ratatui buffer:
//! braille line charts, half-block candlesticks, squarified treemaps and the
//! district choropleth map.

use ratatui::{
    buffer::Buffer,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::Line,
};
use shapla_core::Candle;
use shapla_geo::{point_in_rings, ramp};

fn braille_bit(col: u16, row: u16) -> u16 {
    match (col, row) {
        (0, 0) => 0x01,
        (0, 1) => 0x02,
        (0, 2) => 0x04,
        (0, 3) => 0x40,
        (1, 0) => 0x08,
        (1, 1) => 0x10,
        (1, 2) => 0x20,
        (1, 3) => 0x80,
        _ => 0,
    }
}

fn set_dot(buf: &mut Buffer, cell_x: u16, cell_y: u16, sub_col: u16, sub_row: u16, color: Color) {
    let idx = (cell_x, cell_y);
    let cell = &mut buf[idx];
    let current = cell.symbol().chars().next().unwrap_or(' ');
    let bits = if ('\u{2800}'..='\u{28FF}').contains(&current) {
        current as u32 - 0x2800
    } else {
        0
    };
    let next = bits | braille_bit(sub_col, sub_row) as u32;
    if let Some(ch) = char::from_u32(0x2800 + next) {
        cell.set_symbol(&ch.to_string());
    }
    cell.set_fg(color);
}

fn bresenham(buf: &mut Buffer, area: Rect, x0: i32, y0: i32, x1: i32, y1: i32, color: Color) {
    let sub_w = area.width as i32 * 2;
    let sub_h = area.height as i32 * 4;
    let mut x = x0;
    let mut y = y0;
    let dx = (x1 - x0).abs();
    let dy = -(y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx + dy;
    loop {
        if x >= 0 && y >= 0 && x < sub_w && y < sub_h {
            set_dot(
                buf,
                area.x + (x / 2) as u16,
                area.y + (y / 4) as u16,
                (x % 2) as u16,
                (y % 4) as u16,
                color,
            );
        }
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// Smooth braille line chart. Values are mapped over the whole area.
pub fn braille_line(buf: &mut Buffer, area: Rect, values: &[f64], color: Color, muted: Color) {
    if area.width < 2 || area.height < 2 || values.len() < 2 {
        return;
    }
    let sub_w = area.width as i32 * 2;
    let sub_h = area.height as i32 * 4;
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).max(1e-9);

    // Baseline with a subtle dotted feel.
    for sx in 0..sub_w {
        if sx % 4 == 0 {
            set_dot(
                buf,
                area.x + (sx / 2) as u16,
                area.y + area.height - 1,
                (sx % 2) as u16,
                3,
                muted,
            );
        }
    }

    let points: Vec<(i32, i32)> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = ((i as f64 / (values.len() - 1) as f64) * (sub_w - 1) as f64).round() as i32;
            let y = (((max - *v) / span) * (sub_h - 1) as f64).round() as i32;
            (x, y.max(0).min(sub_h - 1))
        })
        .collect();
    for pair in points.windows(2) {
        bresenham(buf, area, pair[0].0, pair[0].1, pair[1].0, pair[1].1, color);
    }
}

/// Line chart with subtle grid, area fill and an endpoint marker.
pub fn line_chart(buf: &mut Buffer, area: Rect, values: &[f64], color: Color, muted: Color) {
    if area.width < 4 || area.height < 4 || values.len() < 2 {
        return;
    }
    let sub_w = area.width as i32 * 2;
    let sub_h = area.height as i32 * 4;
    let min = values.iter().copied().fold(f64::INFINITY, f64::min);
    let max = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).max(1e-9);

    // Horizontal grid at quarter intervals.
    for y in [sub_h / 4, sub_h / 2, sub_h * 3 / 4] {
        for sx in (0..sub_w).step_by(4) {
            set_dot(
                buf,
                area.x + (sx / 2) as u16,
                area.y + (y / 4) as u16,
                (sx % 2) as u16,
                (y % 4) as u16,
                muted,
            );
        }
    }
    let points: Vec<(i32, i32)> = values
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let x = ((i as f64 / (values.len() - 1) as f64) * (sub_w - 1) as f64).round() as i32;
            let y = ((max - *v) / span * (sub_h - 3) as f64).round() as i32;
            (x, (y + 1).clamp(1, sub_h - 2))
        })
        .collect();
    // Area fill below the line (dim dots).
    for (x, y) in &points {
        for sy in (*y + 1)..sub_h {
            set_dot(
                buf,
                area.x + (*x / 2) as u16,
                area.y + (sy / 4) as u16,
                (*x % 2) as u16,
                (sy % 4) as u16,
                muted,
            );
        }
    }
    for pair in points.windows(2) {
        bresenham(buf, area, pair[0].0, pair[0].1, pair[1].0, pair[1].1, color);
    }
    if let Some((x, y)) = points.last() {
        let cx = area.x + (*x / 2) as u16;
        let cy = area.y + (*y / 4) as u16;
        buf.set_string(
            cx.min(area.right() - 1),
            cy.min(area.bottom() - 1),
            "●",
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        );
    }
}

/// Half-block candlestick chart with a volume strip at the bottom.
pub fn candlestick(
    buf: &mut Buffer,
    area: Rect,
    candles: &[Candle],
    up: Color,
    down: Color,
    muted: Color,
    show_volume: bool,
) {
    if area.width < 4 || area.height < 6 || candles.is_empty() {
        return;
    }
    let vol_h = if show_volume {
        (area.height / 5).max(2)
    } else {
        0
    };
    let price_h = area.height.saturating_sub(vol_h + 1);
    if price_h < 2 {
        return;
    }

    let min = candles.iter().map(|c| c.low).fold(f64::INFINITY, f64::min);
    let max = candles
        .iter()
        .map(|c| c.high)
        .fold(f64::NEG_INFINITY, f64::max);
    let span = (max - min).max(1e-9);
    let max_vol = candles
        .iter()
        .map(|c| c.volume)
        .fold(0.0f64, f64::max)
        .max(1.0);

    let n = candles.len().min(area.width as usize);
    let visible = &candles[candles.len() - n..];

    // Grid lines.
    for row in [area.height / 4, area.height / 2, area.height * 3 / 4] {
        for x in area.x..area.x + area.width {
            buf[(x, area.y + row)].set_symbol("·").set_fg(muted);
        }
    }

    for (i, c) in visible.iter().enumerate() {
        let x = area.x + i as u16;
        let to_row = |price: f64| -> u16 {
            let t = ((max - price) / span) * price_h as f64;
            area.y + t.round().clamp(0.0, price_h as f64 - 1.0) as u16
        };
        let hi = to_row(c.high);
        let lo = to_row(c.low);
        let open = to_row(c.open);
        let close = to_row(c.close);
        let color = if c.close >= c.open { up } else { down };

        for y in hi..=lo {
            buf[(x, y)].set_symbol("│").set_fg(color);
        }
        let body_top = open.min(close);
        let body_bottom = open.max(close);
        for y in body_top..=body_bottom {
            buf[(x, y)].set_symbol("█").set_fg(color);
        }
        if show_volume {
            let vh = ((c.volume / max_vol) * vol_h as f64).round().max(1.0) as u16;
            let base = area.y + area.height - 1;
            for y in base.saturating_sub(vh - 1)..=base {
                buf[(x, y)]
                    .set_symbol("▄")
                    .set_fg(if color == up { muted } else { down });
            }
        }
    }
}

/// Squarified-by-weights treemap, coloured by percentage change.
pub fn treemap(
    buf: &mut Buffer,
    area: Rect,
    items: &[(String, f64, f64)],
    up: Color,
    down: Color,
    text: Color,
    muted: Color,
) {
    if area.width < 2 || area.height < 2 || items.is_empty() {
        return;
    }
    let mut cells: Vec<(Rect, &str, f64, f64)> = Vec::new();
    squarify(area, items, &mut cells);
    for (rect, label, change, weight) in cells {
        if rect.width < 3 || rect.height < 3 {
            continue;
        }
        // One-cell gutters keep adjacent sectors visually separate.
        let rect = Rect {
            x: rect.x + 1,
            y: rect.y + 1,
            width: rect.width.saturating_sub(2),
            height: rect.height.saturating_sub(2),
        };
        if rect.width == 0 || rect.height == 0 {
            continue;
        }
        let _ = weight;
        let color = if change > 0.0 {
            up
        } else if change < 0.0 {
            down
        } else {
            muted
        };
        buf.set_style(rect, Style::default().bg(color));
        if rect.width >= 4 && rect.height >= 2 {
            let pct = format!("{:+.1}%", change);
            let style = Style::default()
                .fg(text)
                .add_modifier(Modifier::BOLD)
                .bg(color);
            if rect.height >= 4 && rect.width >= 6 {
                // Two-line label on larger cells: name then signed change.
                let name = truncate_label(label, rect.width as usize);
                let px = rect.x + (rect.width.saturating_sub(name.len() as u16)) / 2;
                let py = rect.y + rect.height / 2 - 1;
                buf.set_string(px, py, &name, style);
                let cx = rect.x + (rect.width.saturating_sub(pct.len() as u16)) / 2;
                buf.set_string(cx, py + 1, &pct, style);
            } else {
                let one = if label.len() + pct.len() < rect.width as usize {
                    format!("{} {}", label, pct)
                } else {
                    truncate_label(label, rect.width as usize)
                };
                let x = rect.x + (rect.width.saturating_sub(one.len() as u16)) / 2;
                buf.set_string(x, rect.y + rect.height / 2, &one, style);
            }
        }
    }
}

fn truncate_label(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    if max <= 1 {
        return "…".into();
    }
    let mut out: String = s.chars().take(max - 1).collect();
    out.push('…');
    out
}

fn worst_ratio(sizes: &[f64], side: f64) -> f64 {
    let sum: f64 = sizes.iter().sum();
    if sum <= 0.0 || side <= 0.0 {
        return f64::INFINITY;
    }
    let max = sizes.iter().copied().fold(0.0f64, f64::max);
    let min = sizes.iter().copied().fold(f64::INFINITY, f64::min);
    (side * side * max / (sum * sum)).max(sum * sum / (side * side * min))
}

/// Squarified treemap: width/height of each cell is proportional to its weight.
fn squarify<'a>(
    area: Rect,
    items: &'a [(String, f64, f64)],
    out: &mut Vec<(Rect, &'a str, f64, f64)>,
) {
    let total: f64 = items.iter().map(|i| i.2.abs().max(0.01)).sum();
    if total <= 0.0 || area.width == 0 || area.height == 0 {
        return;
    }
    let scale = area.width as f64 * area.height as f64 / total;
    let mut queue: Vec<(usize, f64)> = items
        .iter()
        .enumerate()
        .map(|(i, item)| (i, item.2.abs().max(0.01)))
        .collect();
    queue.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut rect = area;
    while !queue.is_empty() && rect.width > 0 && rect.height > 0 {
        let side = rect.width.min(rect.height) as f64;
        let mut row: Vec<(usize, f64)> = Vec::new();
        while let Some(next) = queue.first().copied() {
            let mut sizes: Vec<f64> = row.iter().map(|(_, w)| *w * scale).collect();
            sizes.push(next.1 * scale);
            let current_worst = if row.is_empty() {
                f64::INFINITY
            } else {
                worst_ratio(&sizes[..sizes.len() - 1], side)
            };
            if row.is_empty() || worst_ratio(&sizes, side) <= current_worst {
                row.push(next);
                queue.remove(0);
            } else {
                break;
            }
        }
        if row.is_empty() {
            break;
        }
        let row_sum: f64 = row.iter().map(|(_, w)| *w * scale).sum();
        if rect.width >= rect.height {
            let row_w = (row_sum / rect.height as f64).round().max(1.0) as u16;
            let row_w = row_w.min(rect.width);
            let mut x = rect.x;
            for (idx, w) in &row {
                let h = ((*w * scale / row_w as f64).round().max(1.0) as u16).min(rect.height);
                out.push((
                    Rect {
                        x,
                        y: rect.y,
                        width: row_w,
                        height: h,
                    },
                    items[*idx].0.as_str(),
                    items[*idx].1,
                    items[*idx].2,
                ));
                x = x.saturating_add(row_w);
            }
            rect = Rect {
                x: rect.x + row_w,
                y: rect.y,
                width: rect.width.saturating_sub(row_w),
                height: rect.height,
            };
        } else {
            let row_h = (row_sum / rect.width as f64).round().max(1.0) as u16;
            let row_h = row_h.min(rect.height);
            let mut y = rect.y;
            for (idx, w) in &row {
                let wpx = ((*w * scale / row_h as f64).round().max(1.0) as u16).min(rect.width);
                out.push((
                    Rect {
                        x: rect.x,
                        y,
                        width: wpx,
                        height: row_h,
                    },
                    items[*idx].0.as_str(),
                    items[*idx].1,
                    items[*idx].2,
                ));
                y = y.saturating_add(row_h);
            }
            rect = Rect {
                x: rect.x,
                y: rect.y + row_h,
                width: rect.width,
                height: rect.height.saturating_sub(row_h),
            };
        }
    }
}

/// One drawable admin unit, built from the embedded simplified polygons.
pub struct MapShape<'a> {
    pub rings: &'a [Vec<[f64; 2]>],
    pub value: f64,
    pub centroid: (f64, f64),
    pub selected: bool,
    /// Short label drawn at the centroid when the cell is large enough.
    pub label: Option<&'a str>,
}

/// Braille choropleth over real admin polygons.
pub fn choropleth_map(
    buf: &mut Buffer,
    area: Rect,
    shapes: &[MapShape<'_>],
    gold: Color,
    teal: Color,
    label_color: Color,
    anim_phase: f64,
) {
    if area.width < 4 || area.height < 4 || shapes.is_empty() {
        return;
    }
    let sub_w = area.width as u32 * 2;
    let sub_h = area.height as u32 * 4;

    for shape in shapes {
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for ring in shape.rings {
            for [x, y] in ring {
                min_x = min_x.min(*x);
                max_x = max_x.max(*x);
                min_y = min_y.min(*y);
                max_y = max_y.max(*y);
            }
        }
        let sx0 = (min_x * sub_w as f64).floor() as i32;
        let sx1 = (max_x * sub_w as f64).ceil() as i32;
        let sy0 = (min_y * sub_h as f64).floor() as i32;
        let sy1 = (max_y * sub_h as f64).ceil() as i32;
        let (r, g, b) = ramp(shape.value);
        let color = if shape.selected {
            // Selection pulse: brightness breathes with the animation clock.
            let factor = (1.0 + 0.35 * anim_phase).clamp(0.6, 1.4);
            match gold {
                Color::Rgb(gr, gg, gb) => Color::Rgb(
                    (gr as f64 * factor).clamp(0.0, 255.0) as u8,
                    (gg as f64 * factor).clamp(0.0, 255.0) as u8,
                    (gb as f64 * factor).clamp(0.0, 255.0) as u8,
                ),
                other => other,
            }
        } else {
            Color::Rgb(r, g, b)
        };
        for sx in sx0..=sx1 {
            for sy in sy0..=sy1 {
                if sx < 0 || sy < 0 || sx >= sub_w as i32 || sy >= sub_h as i32 {
                    continue;
                }
                let nx = sx as f64 / sub_w as f64;
                let ny = sy as f64 / sub_h as f64;
                if point_in_rings(nx, ny, shape.rings) {
                    set_dot(
                        buf,
                        area.x + (sx / 2) as u16,
                        area.y + (sy / 4) as u16,
                        (sx % 2) as u16,
                        (sy % 4) as u16,
                        color,
                    );
                }
            }
        }
        if shape.selected {
            for ring in shape.rings {
                for pair in ring.windows(2) {
                    let a = (
                        (pair[0][0] * sub_w as f64).round() as i32,
                        (pair[0][1] * sub_h as f64).round() as i32,
                    );
                    let b = (
                        (pair[1][0] * sub_w as f64).round() as i32,
                        (pair[1][1] * sub_h as f64).round() as i32,
                    );
                    bresenham(buf, area, a.0, a.1, b.0, b.1, gold);
                }
            }
        }
    }
    for shape in shapes {
        if let Some(label) = shape.label {
            if label.is_empty() {
                continue;
            }
            let (nx, ny) = shape.centroid;
            let x = area.x
                + ((nx * area.width as f64) as u16)
                    .min(area.width.saturating_sub(label.len() as u16));
            let y = area.y + ((ny * area.height as f64) as u16).min(area.height.saturating_sub(1));
            buf.set_string(
                x,
                y,
                label,
                Style::default()
                    .fg(label_color)
                    .add_modifier(Modifier::BOLD),
            );
        }
    }
    if let Some(shape) = shapes.iter().find(|s| s.selected) {
        let (nx, ny) = shape.centroid;
        let x = area.x + ((nx * area.width as f64) as u16).min(area.width.saturating_sub(1));
        let y = area.y + ((ny * area.height as f64) as u16).min(area.height.saturating_sub(1));
        buf.set_string(
            x,
            y,
            "◆",
            Style::default().fg(teal).add_modifier(Modifier::BOLD),
        );
    }
}

/// A compact single-line bar used for advance/decline and exposure rows.
pub fn mini_bar(buf: &mut Buffer, area: Rect, value: f64, color: Color, bg: Color) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    buf.set_style(area, Style::default().bg(bg));
    let filled = ((value.clamp(0.0, 1.0)) * area.width as f64).round() as u16;
    if filled > 0 {
        let bar = Rect {
            x: area.x,
            y: area.y,
            width: filled.min(area.width),
            height: area.height,
        };
        buf.set_style(bar, Style::default().bg(color));
    }
}

pub fn line(text: impl Into<String>, color: Color) -> Line<'static> {
    Line::from(ratatui::text::Span::styled(
        text.into(),
        Style::default().fg(color),
    ))
}

#[cfg(test)]
mod treemap_tests {
    use super::*;

    #[test]
    fn squarify_creates_multiple_cells() {
        let items = vec![
            ("Textile".into(), 2.3, 1000.0),
            ("Bank".into(), 1.4, 400.0),
            ("Pharma".into(), 0.2, 300.0),
            ("Misc".into(), 0.8, 200.0),
            ("Insurance".into(), 1.3, 150.0),
            ("Engineering".into(), 0.1, 120.0),
            ("FuelPower".into(), -0.1, 100.0),
            ("MutFund".into(), 3.0, 90.0),
            ("Other".into(), 0.7, 60.0),
        ];
        let mut cells = Vec::new();
        squarify(
            Rect {
                x: 0,
                y: 0,
                width: 55,
                height: 28,
            },
            &items,
            &mut cells,
        );
        assert!(cells.len() >= 6, "cells={}", cells.len());
    }
}
