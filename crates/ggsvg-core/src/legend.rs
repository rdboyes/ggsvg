//! Legends drawn to the right of the panel, stacked top to bottom.

use crate::mapping::{ColorScale, NumScale, Resolved};
use crate::render::Ctx;
use crate::scale;
use crate::svg::{esc, n};
use crate::Geom;

const KEY: f64 = 18.0; // row height of one legend entry
const GAP: f64 = 16.0; // space between legends

fn text_width(s: &str, font_size: f64) -> f64 {
    s.chars().count() as f64 * font_size * 0.6
}

/// Tick values of a numeric legend, always inside its domain.
fn legend_values(domain: (f64, f64)) -> (Vec<f64>, f64) {
    let step = scale::nice_step(domain.1 - domain.0, 3);
    let mut v = scale::ticks(domain, 3);
    if v.len() < 2 {
        v = vec![domain.0, domain.1];
    }
    (v, step)
}

/// Width needed for all legends (0 when there are none).
pub fn width(r: &Resolved, fs: f64) -> f64 {
    let mut w: f64 = 0.0;
    let mut fit = |title: &str, labels: &[String], key_w: f64| {
        let label_w = labels.iter().map(|l| text_width(l, fs)).fold(0.0, f64::max);
        w = w.max(text_width(title, fs)).max(key_w + 8.0 + label_w);
    };
    match &r.color {
        ColorScale::Constant(_) => {}
        ColorScale::Categorical { title, levels, .. } => fit(title, levels, KEY),
        ColorScale::Continuous { title, domain, .. } => {
            let (v, step) = legend_values(*domain);
            fit(title, &v.iter().map(|&x| scale::format_tick(x, step)).collect::<Vec<_>>(), KEY);
        }
    }
    for s in [&r.size, &r.alpha].into_iter().flatten() {
        let (v, step) = legend_values(s.domain);
        let key_w = if s.area { 2.0 * s.range.1 } else { KEY };
        fit(&s.title, &v.iter().map(|&x| scale::format_tick(x, step)).collect::<Vec<_>>(), key_w);
    }
    if w == 0.0 { 0.0 } else { w + 24.0 }
}

pub fn draw(ctx: &mut Ctx, r: &Resolved, geom: Geom, left: f64, top: f64) {
    let t = ctx.theme;
    let fs = t.font_size;
    let title_attrs = format!(r#"font-size="{}" font-weight="bold" fill="{}""#, n(fs), esc(&t.text));
    let label_attrs = format!(r#"font-size="{}" fill="{}""#, n(fs), esc(&t.subtle_text));
    let x = left + 16.0;
    let mut y = top;
    ctx.svg.open(r#"g class="legend""#);

    match &r.color {
        ColorScale::Constant(_) => {}
        ColorScale::Categorical { title, levels, colors } => {
            ctx.svg.text(x, y + fs, title, &title_attrs);
            y += fs + 8.0;
            for (l, c) in levels.iter().zip(colors) {
                let cy = y + KEY / 2.0;
                match geom {
                    Geom::Point => ctx.svg.circle(x + KEY / 2.0, cy, 5.0, &format!(r#"fill="{}""#, esc(c))),
                    Geom::Line => ctx.svg.line(x, cy, x + KEY, cy, &format!(r#"stroke="{}" stroke-width="2.5""#, esc(c))),
                    Geom::Histogram => ctx.svg.rect(x + 2.0, cy - 7.0, 14.0, 14.0, &format!(r#"fill="{}""#, esc(c))),
                }
                ctx.svg.text(x + KEY + 8.0, y + KEY / 2.0 + fs * 0.35, l, &label_attrs);
                y += KEY;
            }
            y += GAP;
        }
        ColorScale::Continuous { title, domain, stops } => {
            ctx.svg.text(x, y + fs, title, &title_attrs);
            y += fs + 8.0;
            let h = 110.0;
            let stops_svg: Vec<String> = stops
                .iter()
                .enumerate()
                .map(|(i, s)| {
                    let off = i as f64 / (stops.len().max(2) - 1) as f64;
                    format!(r#"<stop offset="{}" stop-color="{}"/>"#, n(off), esc(s))
                })
                .collect();
            ctx.svg.raw(&format!(
                r#"<defs><linearGradient id="ggsvg-color" x1="0" y1="1" x2="0" y2="0">{}</linearGradient></defs>"#,
                stops_svg.join("")
            ));
            ctx.svg.rect(x, y, 12.0, h, r#"fill="url(#ggsvg-color)""#);
            let (vals, step) = legend_values(*domain);
            for v in vals {
                let ty = y + h - (v - domain.0) / (domain.1 - domain.0) * h;
                ctx.svg.line(x + 12.0, ty, x + 15.0, ty, &format!(r#"stroke="{}""#, esc(&t.subtle_text)));
                ctx.svg.text(x + KEY + 8.0, ty + fs * 0.35, &scale::format_tick(v, step), &label_attrs);
            }
            y += h + GAP;
        }
    }

    let base_color = match &r.color {
        ColorScale::Constant(c) => c.clone(),
        _ => t.subtle_text.clone(),
    };
    if let Some(s) = &r.size {
        y = num_legend(ctx, s, x, y, &title_attrs, &label_attrs, |ctx, s, cx, cy, v| {
            let rad = s.map(v);
            ctx.svg.circle(cx + s.range.1, cy, rad, &format!(r#"fill="{}" fill-opacity="0.85""#, esc(&base_color)));
        });
    }
    if let Some(s) = &r.alpha {
        num_legend(ctx, s, x, y, &title_attrs, &label_attrs, |ctx, s, cx, cy, v| {
            ctx.svg.circle(cx + KEY / 2.0, cy, 5.0, &format!(r#"fill="{}" fill-opacity="{}""#, esc(&base_color), n(s.map(v))));
        });
    }
    ctx.svg.close("g");
}

/// Draws a numeric legend with one key per tick value; returns the y below it.
fn num_legend(
    ctx: &mut Ctx,
    s: &NumScale,
    x: f64,
    mut y: f64,
    title_attrs: &str,
    label_attrs: &str,
    key: impl Fn(&mut Ctx, &NumScale, f64, f64, f64),
) -> f64 {
    let fs = ctx.theme.font_size;
    ctx.svg.text(x, y + fs, &s.title, title_attrs);
    y += fs + 8.0;
    let key_w = if s.area { 2.0 * s.range.1 } else { KEY };
    let (vals, step) = legend_values(s.domain);
    for v in vals {
        let row_h = if s.area { (2.0 * s.map(v) + 4.0).max(KEY) } else { KEY };
        key(ctx, s, x, y + row_h / 2.0, v);
        ctx.svg.text(x + key_w + 8.0, y + row_h / 2.0 + fs * 0.35, &scale::format_tick(v, step), label_attrs);
        y += row_h;
    }
    y + GAP
}
