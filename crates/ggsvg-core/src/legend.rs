//! Legends, laid out either in a column right of the panel or in rows above it.

use crate::mapping::{ColorScale, NumScale, Resolved};
use crate::scale;
use crate::svg::{Svg, esc, n};
use crate::{Geom, Theme};

const KEY: f64 = 18.0; // height of one legend entry
const GAP: f64 = 16.0; // space between stacked legends (right layout)
const ROW_GAP: f64 = 6.0; // space between legend rows (top layout)
const GRADIENT_LEN: f64 = 110.0;

fn text_width(s: &str, font_size: f64) -> f64 {
    s.chars().count() as f64 * font_size * 0.6
}

enum Key {
    /// Geom-shaped swatch (dot, line or square) in a color.
    Swatch(String),
    Circle { r: f64, color: String, alpha: f64 },
}

impl Key {
    fn width(&self) -> f64 {
        match self {
            Key::Swatch(_) => KEY,
            Key::Circle { r, .. } => (2.0 * r).max(10.0),
        }
    }

    fn height(&self) -> f64 {
        match self {
            Key::Swatch(_) => KEY,
            Key::Circle { r, .. } => (2.0 * r + 4.0).max(KEY),
        }
    }

    /// Draws the key with its left edge at `x`, centered vertically on `cy`, in a slot `slot_w` wide.
    fn draw(&self, svg: &mut Svg, geom: Geom, x: f64, cy: f64, slot_w: f64) {
        let cx = x + slot_w / 2.0;
        match self {
            Key::Swatch(c) => match geom {
                Geom::Point => svg.circle(cx, cy, 5.0, &format!(r#"fill="{}""#, esc(c))),
                Geom::Line => svg.line(x, cy, x + slot_w, cy, &format!(r#"stroke="{}" stroke-width="2.5""#, esc(c))),
                Geom::Histogram => svg.rect(cx - 7.0, cy - 7.0, 14.0, 14.0, &format!(r#"fill="{}""#, esc(c))),
            },
            Key::Circle { r, color, alpha } => {
                svg.circle(cx, cy, *r, &format!(r#"fill="{}" fill-opacity="{}""#, esc(color), n(*alpha)))
            }
        }
    }
}

enum Block {
    Keys { title: String, entries: Vec<(Key, String)> },
    Gradient { title: String, domain: (f64, f64), stops: Vec<String> },
}

/// Tick values of a numeric legend, always inside its domain.
fn legend_values(domain: (f64, f64)) -> Vec<(f64, String)> {
    let step = scale::nice_step(domain.1 - domain.0, 3);
    let mut v = scale::ticks(domain, 3);
    if v.len() < 2 {
        v = vec![domain.0, domain.1];
    }
    v.into_iter().map(|x| (x, scale::format_tick(x, step))).collect()
}

fn blocks(r: &Resolved, theme: &Theme) -> Vec<Block> {
    let mut out = Vec::new();
    match &r.color {
        ColorScale::Constant(_) => {}
        ColorScale::Categorical { title, levels, colors } => out.push(Block::Keys {
            title: title.clone(),
            entries: colors.iter().zip(levels).map(|(c, l)| (Key::Swatch(c.clone()), l.clone())).collect(),
        }),
        ColorScale::Continuous { title, domain, stops } => {
            out.push(Block::Gradient { title: title.clone(), domain: *domain, stops: stops.clone() })
        }
    }
    let base = match &r.color {
        ColorScale::Constant(c) => c.clone(),
        _ => theme.subtle_text.clone(),
    };
    let numeric = |s: &NumScale, key: &dyn Fn(f64) -> Key| Block::Keys {
        title: s.title.clone(),
        entries: legend_values(s.domain).into_iter().map(|(v, l)| (key(v), l)).collect(),
    };
    if let Some(s) = &r.size {
        out.push(numeric(s, &|v| Key::Circle { r: s.map(v), color: base.clone(), alpha: 0.85 }));
    }
    if let Some(s) = &r.alpha {
        out.push(numeric(s, &|v| Key::Circle { r: 5.0, color: base.clone(), alpha: s.map(v) }));
    }
    out
}

fn gradient_def(svg: &mut Svg, stops: &[String], vertical: bool) {
    let stops_svg: Vec<String> = stops
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let off = i as f64 / (stops.len().max(2) - 1) as f64;
            format!(r#"<stop offset="{}" stop-color="{}"/>"#, n(off), esc(s))
        })
        .collect();
    let dir = if vertical { r#"x1="0" y1="1" x2="0" y2="0""# } else { r#"x1="0" y1="0" x2="1" y2="0""# };
    svg.raw(&format!(r#"<defs><linearGradient id="ggsvg-color" {dir}>{}</linearGradient></defs>"#, stops_svg.join("")));
}

struct Style {
    title: String,
    label: String,
    tick: String,
}

fn style(t: &Theme) -> Style {
    let fs = n(t.font_size);
    Style {
        title: format!(r#"font-size="{fs}" font-weight="bold" fill="{}""#, esc(&t.text)),
        label: format!(r#"font-size="{fs}" fill="{}""#, esc(&t.subtle_text)),
        tick: format!(r#"stroke="{}""#, esc(&t.subtle_text)),
    }
}

/// Width of the right-hand legend column (0 when there are no legends).
pub fn right_width(r: &Resolved, theme: &Theme) -> f64 {
    let fs = theme.font_size;
    let mut w: f64 = 0.0;
    for b in blocks(r, theme) {
        let (title, inner) = match &b {
            Block::Keys { title, entries } => {
                let key_w = entries.iter().map(|(k, _)| k.width()).fold(0.0, f64::max);
                let label_w = entries.iter().map(|(_, l)| text_width(l, fs)).fold(0.0, f64::max);
                (title, key_w + 8.0 + label_w)
            }
            Block::Gradient { title, domain, .. } => {
                let label_w = legend_values(*domain).iter().map(|(_, l)| text_width(l, fs)).fold(0.0, f64::max);
                (title, KEY + 8.0 + label_w)
            }
        };
        w = w.max(text_width(title, fs)).max(inner);
    }
    if w == 0.0 { 0.0 } else { w + 24.0 }
}

/// Legends stacked in a column whose left edge is `left`. Returns the height used.
pub fn draw_right(svg: &mut Svg, r: &Resolved, theme: &Theme, geom: Geom, left: f64, top: f64) -> f64 {
    let fs = theme.font_size;
    let st = style(theme);
    let x = left + 16.0;
    let mut y = top;
    svg.open(r#"g class="legend""#);
    for b in blocks(r, theme) {
        match b {
            Block::Keys { title, entries } => {
                svg.text(x, y + fs, &title, &st.title);
                y += fs + 8.0;
                let key_w = entries.iter().map(|(k, _)| k.width()).fold(0.0, f64::max);
                for (k, l) in entries {
                    let cy = y + k.height() / 2.0;
                    k.draw(svg, geom, x, cy, key_w);
                    svg.text(x + key_w + 8.0, cy + fs * 0.35, &l, &st.label);
                    y += k.height();
                }
            }
            Block::Gradient { title, domain, stops } => {
                svg.text(x, y + fs, &title, &st.title);
                y += fs + 8.0;
                gradient_def(svg, &stops, true);
                svg.rect(x, y, 12.0, GRADIENT_LEN, r#"fill="url(#ggsvg-color)""#);
                for (v, l) in legend_values(domain) {
                    let ty = y + GRADIENT_LEN - (v - domain.0) / (domain.1 - domain.0) * GRADIENT_LEN;
                    svg.line(x + 12.0, ty, x + 15.0, ty, &st.tick);
                    svg.text(x + KEY + 8.0, ty + fs * 0.35, &l, &st.label);
                }
                y += GRADIENT_LEN;
            }
        }
        y += GAP;
    }
    svg.close("g");
    y - top
}

/// Legends in rows starting at (`left`, `top`), wrapping at `right`. Returns the height used.
pub fn draw_top(svg: &mut Svg, r: &Resolved, theme: &Theme, geom: Geom, left: f64, top: f64, right: f64) -> f64 {
    let fs = theme.font_size;
    let st = style(theme);
    let mut y = top;
    let blocks = blocks(r, theme);
    if blocks.is_empty() {
        return 0.0;
    }
    svg.open(r#"g class="legend""#);
    for b in blocks {
        match b {
            Block::Keys { title, entries } => {
                let row_h = entries.iter().map(|(k, _)| k.height()).fold(KEY, f64::max);
                let mut x = left;
                if !title.is_empty() {
                    svg.text(x, y + row_h / 2.0 + fs * 0.35, &title, &st.title);
                    x += text_width(&title, fs) + 12.0;
                }
                let start = x;
                for (k, l) in entries {
                    let item_w = k.width() + 6.0 + text_width(&l, fs) + 16.0;
                    if x > start && x + item_w > right {
                        x = start;
                        y += row_h;
                    }
                    let cy = y + row_h / 2.0;
                    k.draw(svg, geom, x, cy, k.width());
                    svg.text(x + k.width() + 6.0, cy + fs * 0.35, &l, &st.label);
                    x += item_w;
                }
                y += row_h + ROW_GAP;
            }
            Block::Gradient { title, domain, stops } => {
                let mut x = left;
                svg.text(x, y + 10.0, &title, &st.title);
                x += text_width(&title, fs) + 12.0;
                gradient_def(svg, &stops, false);
                svg.rect(x, y + 1.0, GRADIENT_LEN, 10.0, r#"fill="url(#ggsvg-color)""#);
                for (v, l) in legend_values(domain) {
                    let tx = x + (v - domain.0) / (domain.1 - domain.0) * GRADIENT_LEN;
                    svg.line(tx, y + 11.0, tx, y + 14.0, &st.tick);
                    svg.text(tx, y + 14.0 + fs, &l, &format!(r#"{} text-anchor="middle""#, st.label));
                }
                y += 14.0 + fs + 4.0 + ROW_GAP;
            }
        }
    }
    svg.close("g");
    y - top
}

/// Height `draw_top` would use.
pub fn top_height(r: &Resolved, theme: &Theme, geom: Geom, left: f64, right: f64) -> f64 {
    draw_top(&mut Svg::fragment(), r, theme, geom, left, 0.0, right)
}
