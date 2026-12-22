//! Legends (ggplot's guides): one per scale, merged when scales share a title and levels.

use crate::build::{self, AesScale, Built};
use crate::draw::{self, Look};
use crate::palette;
use crate::scale;
use crate::spec::{Channel, Geom, PlotSpec};
use crate::svg::{Svg, esc, n};
use crate::theme::Theme;

pub enum Guide {
    /// Keys with labels; each key overrides some channels of every contributing layer's look.
    Legend { title: String, labels: Vec<String>, keys: Vec<Vec<(Channel, String)>>, layers: Vec<usize> },
    Colorbar { title: String, domain: (f64, f64), stops: Vec<String> },
}

const BAR_LONG: f64 = 5.0 * 17.0;
const BAR_SHORT: f64 = 17.0;
const GAP: f64 = 14.0;

fn text_w(s: &str, fs: f64) -> f64 {
    s.chars().count() as f64 * fs * 0.6
}

fn legend_breaks(domain: (f64, f64)) -> Vec<(f64, String)> {
    let step = scale::nice_step(domain.1 - domain.0, 4);
    let mut v: Vec<f64> = scale::ticks(domain, 4).into_iter().filter(|x| *x >= domain.0 - 1e-9 && *x <= domain.1 + 1e-9).collect();
    if v.len() < 2 {
        v = vec![domain.0, domain.1];
    }
    v.into_iter().map(|x| (x, scale::format_tick(x, step))).collect()
}

pub fn guides(spec: &PlotSpec, b: &Built) -> Vec<Guide> {
    let mut out: Vec<Guide> = Vec::new();
    let layers_using = |chs: &[Channel]| -> Vec<usize> {
        (0..b.layers.len()).filter(|&i| chs.iter().any(|c| b.layers[i].data.has(c.name()))).collect()
    };
    // (title, levels, channels, mapped values per channel)
    type Merged = (String, Vec<String>, Vec<Channel>, Vec<Vec<String>>);
    let mut merged: Vec<Merged> = Vec::new();
    for (&ch, s) in &b.aes {
        match s {
            AesScale::Discrete { title, levels, values } => {
                if let Some(m) = merged.iter_mut().find(|m| m.0 == *title && m.1 == *levels) {
                    m.2.push(ch);
                    m.3.push(values.clone());
                } else {
                    merged.push((title.clone(), levels.clone(), vec![ch], vec![values.clone()]));
                }
            }
            AesScale::Continuous { title, domain } => match ch {
                Channel::Color | Channel::Fill => {
                    let pal = if ch == Channel::Fill { &spec.scales.fill } else { &spec.scales.color };
                    out.push(Guide::Colorbar { title: title.clone(), domain: *domain, stops: palette::colorbar_stops(pal, &spec.theme, *domain) });
                }
                _ => {
                    let range = if ch == Channel::Size { spec.scales.size_range } else { spec.scales.alpha_range };
                    let brk = legend_breaks(*domain);
                    out.push(Guide::Legend {
                        title: title.clone(),
                        labels: brk.iter().map(|b| b.1.clone()).collect(),
                        keys: brk.iter().map(|(v, _)| vec![(ch, scale::format_number(build::continuous_num(ch, *domain, range, *v)))]).collect(),
                        layers: layers_using(&[ch]),
                    });
                }
            },
        }
    }
    for (title, levels, chs, values) in merged {
        let keys = (0..levels.len()).map(|k| chs.iter().zip(&values).map(|(c, v)| (*c, v[k].clone())).collect()).collect();
        out.insert(0, Guide::Legend { title, labels: levels, keys, layers: layers_using(&chs) });
    }
    out
}

fn key_look(spec: &PlotSpec, geom: Geom, layer: usize, overrides: &[(Channel, String)]) -> Look {
    let mut lk = draw::defaults(geom, &spec.layers[layer].params, &spec.theme);
    for (c, v) in overrides {
        match c {
            Channel::Color => lk.color = Some(v.clone()),
            Channel::Fill => lk.fill = Some(v.clone()),
            Channel::Alpha => lk.alpha = v.parse().ok(),
            Channel::Size => lk.size = v.parse().unwrap_or(lk.size),
            Channel::Shape => lk.shape = draw::shape_by_name(v).unwrap_or(lk.shape),
            Channel::Linetype => lk.linetype = draw::linetype_by_name(v).unwrap_or(lk.linetype),
            _ => {}
        }
    }
    // A mapped color on a geom whose default has no fill still shows: use it for the swatch.
    if lk.fill.is_none() && lk.color.is_none() {
        lk.color = Some(spec.theme.subtle_text.clone());
    }
    lk
}

fn key_box(spec: &PlotSpec, b: &Built, layers: &[usize], keys: &[Vec<(Channel, String)>]) -> f64 {
    let mut s: f64 = 17.0;
    for k in keys {
        for &l in layers {
            let g = b.layers[l].geom;
            s = s.max(draw::key_size(g, &key_look(spec, g, l, k)));
        }
    }
    s
}

/// (width, height) of a guide.
pub fn size(g: &Guide, spec: &PlotSpec, b: &Built, vertical: bool) -> (f64, f64) {
    let fs = spec.theme.font_size;
    let lab = fs * 0.9;
    let title_h = fs * 1.6;
    match g {
        Guide::Legend { title, labels, keys, layers } => {
            let k = key_box(spec, b, layers, keys);
            let label_w = labels.iter().map(|l| text_w(l, lab)).fold(0.0, f64::max);
            if vertical {
                (text_w(title, fs).max(k + 6.0 + label_w), title_h + k * labels.len() as f64)
            } else {
                let items: f64 = labels.iter().map(|l| k + 5.0 + text_w(l, lab) + 10.0).sum();
                (text_w(title, fs) + 10.0 + items, k.max(fs * 1.2))
            }
        }
        Guide::Colorbar { title, domain, .. } => {
            let label_w = legend_breaks(*domain).iter().map(|l| text_w(&l.1, lab)).fold(0.0, f64::max);
            if vertical {
                (text_w(title, fs).max(BAR_SHORT + 6.0 + label_w), title_h + BAR_LONG)
            } else {
                (text_w(title, fs) + 10.0 + BAR_LONG + label_w, BAR_SHORT + lab + 6.0)
            }
        }
    }
}

/// Total size of all guides stacked (vertical) or in a row (horizontal).
pub fn total_size(gs: &[Guide], spec: &PlotSpec, b: &Built, vertical: bool) -> (f64, f64) {
    let sizes: Vec<(f64, f64)> = gs.iter().map(|g| size(g, spec, b, vertical)).collect();
    if sizes.is_empty() {
        return (0.0, 0.0);
    }
    let gaps = GAP * (sizes.len() - 1) as f64;
    if vertical {
        (sizes.iter().map(|s| s.0).fold(0.0, f64::max), sizes.iter().map(|s| s.1).sum::<f64>() + gaps)
    } else {
        (sizes.iter().map(|s| s.0).sum::<f64>() + gaps * 2.0, sizes.iter().map(|s| s.1).fold(0.0, f64::max))
    }
}

pub fn draw_all(svg: &mut Svg, gs: &[Guide], spec: &PlotSpec, b: &Built, vertical: bool, x: f64, y: f64) {
    let (mut cx, mut cy) = (x, y);
    for (k, g) in gs.iter().enumerate() {
        let (w, h) = size(g, spec, b, vertical);
        draw(svg, g, spec, b, vertical, cx, cy, k);
        if vertical {
            cy += h + GAP;
        } else {
            cx += w + GAP * 2.0;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw(svg: &mut Svg, g: &Guide, spec: &PlotSpec, b: &Built, vertical: bool, x: f64, y: f64, idx: usize) {
    let t: &Theme = &spec.theme;
    let fs = t.font_size;
    let lab = fs * 0.9;
    let title_attr = format!(r#"font-size="{}" fill="{}""#, n(fs), esc(&t.text));
    let label_attr = format!(r#"font-size="{}" fill="{}""#, n(lab), esc(&t.subtle_text));
    match g {
        Guide::Legend { title, labels, keys, layers } => {
            let k = key_box(spec, b, layers, keys);
            let (mut kx, mut ky) = if vertical {
                svg.text(x, y + fs, title, &title_attr);
                (x, y + fs * 1.6)
            } else {
                svg.text(x, y + k / 2.0 + fs * 0.35, title, &title_attr);
                (x + text_w(title, fs) + 10.0, y)
            };
            for (label, over) in labels.iter().zip(keys) {
                svg.rect(kx, ky, k, k, &format!(r#"fill="{}""#, esc(&t.panel_background)));
                for &l in layers {
                    let geom = b.layers[l].geom;
                    draw::key(svg, geom, &key_look(spec, geom, l, over), kx, ky, k, k);
                }
                svg.text(kx + k + 5.0, ky + k / 2.0 + lab * 0.35, label, &label_attr);
                if vertical {
                    ky += k;
                } else {
                    kx += k + 5.0 + text_w(label, lab) + 10.0;
                }
            }
        }
        Guide::Colorbar { title, domain, stops } => {
            let id = format!("ggsvg-bar-{idx}");
            let st: String = stops
                .iter()
                .enumerate()
                .map(|(i, s)| format!(r#"<stop offset="{}" stop-color="{}"/>"#, n(i as f64 / (stops.len().max(2) - 1) as f64), esc(s)))
                .collect();
            let dir = if vertical { r#"x1="0" y1="1" x2="0" y2="0""# } else { r#"x1="0" y1="0" x2="1" y2="0""# };
            svg.raw(&format!(r#"<defs><linearGradient id="{id}" {dir}>{st}</linearGradient></defs>"#));
            let frac = |v: f64| (v - domain.0) / (domain.1 - domain.0).max(f64::MIN_POSITIVE);
            let tick = format!(r#"stroke="{}" stroke-opacity="0.8""#, esc(&t.background));
            if vertical {
                svg.text(x, y + fs, title, &title_attr);
                let top = y + fs * 1.6;
                svg.rect(x, top, BAR_SHORT, BAR_LONG, &format!(r#"fill="url(#{id})""#));
                for (v, l) in legend_breaks(*domain) {
                    let ty = top + BAR_LONG * (1.0 - frac(v));
                    svg.line(x, ty, x + 4.0, ty, &tick);
                    svg.line(x + BAR_SHORT - 4.0, ty, x + BAR_SHORT, ty, &tick);
                    svg.text(x + BAR_SHORT + 5.0, ty + lab * 0.35, &l, &label_attr);
                }
            } else {
                svg.text(x, y + BAR_SHORT / 2.0 + fs * 0.35, title, &title_attr);
                let left = x + text_w(title, fs) + 10.0;
                svg.rect(left, y, BAR_LONG, BAR_SHORT, &format!(r#"fill="url(#{id})""#));
                for (v, l) in legend_breaks(*domain) {
                    let tx = left + BAR_LONG * frac(v);
                    svg.line(tx, y, tx, y + 4.0, &tick);
                    svg.line(tx, y + BAR_SHORT - 4.0, tx, y + BAR_SHORT, &tick);
                    svg.text(tx, y + BAR_SHORT + lab + 2.0, &l, &format!(r#"{label_attr} text-anchor="middle""#));
                }
            }
        }
    }
}
