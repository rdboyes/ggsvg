//! Drawing geoms (ggplot's `geom_*` draw methods) and their legend keys.

use crate::build::BuiltLayer;
use crate::coord::{Kind, PanelCoord};
use crate::frame::Frame;
use crate::spec::{Geom, Linetype, Params, Shape};
use crate::svg::{Svg, esc, n};
use crate::theme::Theme;

/// Points per millimetre: ggplot's `.pt`. Sizes and line widths are in mm; the page is in px ≈ pt.
pub const PT: f64 = 72.27 / 25.4;

/// Point radius in px for a ggplot point size (includes the default 0.5 stroke).
pub fn point_radius(size: f64) -> f64 {
    0.5 * (size * PT + 0.5 * 96.0 / 25.4 / 2.0)
}

pub fn line_px(linewidth: f64) -> f64 {
    linewidth * PT
}

/// The look of one row (or one legend key): resolved from mapped columns, layer constants and
/// the geom's defaults, in that order.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    pub color: Option<String>,
    pub fill: Option<String>,
    pub alpha: Option<f64>,
    pub size: f64,
    pub linewidth: f64,
    pub shape: Shape,
    pub linetype: Linetype,
}

pub fn shape_by_name(s: &str) -> Option<Shape> {
    Shape::ALL.into_iter().find(|v| v.name() == s)
}

pub fn linetype_by_name(s: &str) -> Option<Linetype> {
    Linetype::PALETTE.into_iter().find(|v| v.name() == s)
}

fn is_point_like(g: Geom) -> bool {
    matches!(g, Geom::Point | Geom::Jitter | Geom::Count | Geom::Qq)
}

/// Default (unmapped) look of a geom, adapted to the theme.
pub fn defaults(geom: Geom, p: &Params, theme: &Theme) -> Look {
    let ink = theme.text.clone();
    let mark = theme.mark.clone();
    let (color, fill) = match geom {
        Geom::Smooth => (Some("#3366ff".to_string()), Some("#999999".to_string())),
        Geom::Boxplot | Geom::Violin | Geom::Crossbar => (Some(ink), Some(theme.panel_background.clone())),
        Geom::Density => (Some(ink), None),
        Geom::Bar | Geom::Col | Geom::Histogram | Geom::Area | Geom::Tile | Geom::Rect | Geom::Bin2d | Geom::Ribbon => {
            (None, Some(mark))
        }
        Geom::Text | Geom::HLine | Geom::VLine | Geom::ABLine => (Some(ink), None),
        Geom::Label => (Some(ink), Some(theme.background.clone())),
        _ => (Some(mark), None),
    };
    let size = match geom {
        Geom::Text | Geom::Label => p.text_size,
        Geom::PointRange => 0.5,
        _ => 1.5,
    };
    let linewidth = match geom {
        Geom::Smooth => 1.0,
        _ => 0.5,
    };
    Look {
        color: p.color.clone().or(color),
        fill: p.fill.clone().or(fill),
        alpha: p.alpha.or(if geom == Geom::Smooth { Some(0.4) } else { None }),
        size: p.size.unwrap_or(size),
        linewidth: p.linewidth.unwrap_or(linewidth),
        shape: p.shape.unwrap_or(Shape::Circle),
        linetype: p.linetype.unwrap_or(Linetype::Solid),
    }
}

/// The look of row `i` of a built layer.
pub(crate) fn look(l: &BuiltLayer, i: usize, base: &Look) -> Look {
    let f = &l.data;
    let mut out = base.clone();
    if let Some(c) = f.cat("color") {
        out.color = Some(c[i].clone());
    }
    if let Some(c) = f.cat("fill") {
        out.fill = Some(c[i].clone());
    }
    if let Some(a) = f.num("alpha") {
        out.alpha = Some(a[i]);
    }
    if let Some(s) = f.num("size") {
        out.size = s[i];
    }
    if let Some(s) = f.cat("shape").and_then(|s| shape_by_name(&s[i])) {
        out.shape = s;
    }
    if let Some(s) = f.cat("linetype").and_then(|s| linetype_by_name(&s[i])) {
        out.linetype = s;
    }
    out
}

fn opacity(name: &str, a: Option<f64>) -> String {
    match a {
        Some(a) if a < 1.0 => format!(r#" {name}="{}""#, n(a)),
        _ => String::new(),
    }
}

/// `fill=…` attributes; alpha applies to fills.
fn fill_attr(fill: Option<&str>, alpha: Option<f64>) -> String {
    match fill {
        Some(f) => format!(r#"fill="{}"{}"#, esc(f), opacity("fill-opacity", alpha)),
        None => r#"fill="none""#.into(),
    }
}

/// `stroke=…` attributes for an outline or line.
fn stroke_attr(look: &Look, alpha: Option<f64>) -> String {
    let Some(c) = &look.color else { return String::new() };
    let w = line_px(look.linewidth);
    let mut s = format!(r#"stroke="{}" stroke-width="{}"{}"#, esc(c), n(w), opacity("stroke-opacity", alpha));
    let pat = look.linetype.pattern();
    if !pat.is_empty() {
        let d: Vec<String> = pat.iter().map(|v| n(v * w.max(1.0))).collect();
        s.push_str(&format!(r#" stroke-dasharray="{}""#, d.join(",")));
    }
    s
}

fn line_attrs(look: &Look) -> String {
    format!(r#"{} stroke-linejoin="round""#, stroke_attr(look, look.alpha))
}

fn area_attrs(look: &Look) -> String {
    format!("{} {}", fill_attr(look.fill.as_deref(), look.alpha), stroke_attr(look, None))
}

/// Draws a point shape (R pch-like) centered at (cx, cy).
pub(crate) fn point(svg: &mut Svg, cx: f64, cy: f64, look: &Look) {
    let r = point_radius(look.size);
    let Some(color) = look.color.clone().or(look.fill.clone()) else { return };
    let c = esc(&color);
    let solid = format!(r#"fill="{c}"{}"#, opacity("fill-opacity", look.alpha));
    let open = format!(r#"fill="none" stroke="{c}" stroke-width="{}"{}"#, n((r * 0.3).clamp(0.8, 2.0)), opacity("stroke-opacity", look.alpha));
    let poly = |k: usize, rot: f64, rr: f64| -> Vec<(f64, f64)> {
        (0..k).map(|j| {
            let a = rot + j as f64 * std::f64::consts::TAU / k as f64;
            (cx + rr * a.sin(), cy - rr * a.cos())
        }).collect()
    };
    let lines = |svg: &mut Svg, segs: &[(f64, f64, f64, f64)]| {
        let d: String = segs.iter().map(|(a, b, c2, d2)| format!("M{},{}L{},{}", n(cx + a), n(cy + b), n(cx + c2), n(cy + d2))).collect();
        svg.path(&d, &open);
    };
    let s = r * 0.89;
    match look.shape {
        Shape::Circle => svg.circle(cx, cy, r, &solid),
        Shape::OpenCircle => svg.circle(cx, cy, r, &open),
        Shape::Triangle => svg.polygon(&poly(3, 0.0, r * 1.25), &solid),
        Shape::OpenTriangle => svg.polygon(&poly(3, 0.0, r * 1.25), &open),
        Shape::Square => svg.rect(cx - s, cy - s, 2.0 * s, 2.0 * s, &solid),
        Shape::OpenSquare => svg.rect(cx - s, cy - s, 2.0 * s, 2.0 * s, &open),
        Shape::Diamond => svg.polygon(&poly(4, 0.0, r * 1.1), &solid),
        Shape::Plus => lines(svg, &[(-r * 1.2, 0.0, r * 1.2, 0.0), (0.0, -r * 1.2, 0.0, r * 1.2)]),
        Shape::Cross => lines(svg, &[(-s, -s, s, s), (-s, s, s, -s)]),
        Shape::Asterisk => lines(svg, &[(-r * 1.2, 0.0, r * 1.2, 0.0), (0.0, -r * 1.2, 0.0, r * 1.2), (-s, -s, s, s), (-s, s, s, -s)]),
        Shape::SquareCross => {
            svg.rect(cx - s, cy - s, 2.0 * s, 2.0 * s, &open);
            lines(svg, &[(-s, -s, s, s), (-s, s, s, -s)]);
        }
    }
}

fn group_rows(f: &Frame, rows: &[usize]) -> Vec<Vec<usize>> {
    let mut map: std::collections::BTreeMap<usize, Vec<usize>> = std::collections::BTreeMap::new();
    for &i in rows {
        map.entry(f.group[i]).or_default().push(i);
    }
    map.into_values().collect()
}

fn col<'a>(f: &'a Frame, name: &str) -> Option<&'a [f64]> {
    f.num(name)
}

/// Draws a path, splitting into segments when the look changes along it (e.g. continuous color).
fn path(svg: &mut Svg, c: &PanelCoord, pts: &[(f64, f64)], looks: &[Look]) {
    if pts.len() < 2 {
        return;
    }
    if looks.windows(2).all(|w| w[0] == w[1]) {
        svg.polyline(&c.path(pts), &line_attrs(&looks[0]));
    } else {
        for k in 0..pts.len() - 1 {
            svg.polyline(&c.path(&pts[k..k + 2]), &line_attrs(&looks[k]));
        }
    }
}

/// Draws one layer's rows that fall in a panel.
pub(crate) fn layer(svg: &mut Svg, c: &PanelCoord, l: &BuiltLayer, rows: &[usize], theme: &Theme) {
    let f = &l.data;
    let base = defaults(l.geom, &l.params, theme);
    let lk = |i: usize| look(l, i, &base);
    let (x, y) = (col(f, "x"), col(f, "y"));
    let (ymin, ymax) = (col(f, "ymin"), col(f, "ymax"));
    let (xmin, xmax) = (col(f, "xmin"), col(f, "xmax"));
    match l.geom {
        g if is_point_like(g) => {
            let (Some(x), Some(y)) = (x, y) else { return };
            for &i in rows {
                let (px, py) = c.to_page(x[i], y[i]);
                point(svg, px, py, &lk(i));
            }
        }
        Geom::Line | Geom::Path | Geom::Step | Geom::Freqpoly | Geom::Ecdf => {
            let (Some(x), Some(y)) = (x, y) else { return };
            for mut g in group_rows(f, rows) {
                if l.geom != Geom::Path {
                    g.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
                }
                let mut pts: Vec<(f64, f64)> = g.iter().map(|&i| (x[i], y[i])).collect();
                let mut looks: Vec<Look> = g.iter().map(|&i| lk(i)).collect();
                if matches!(l.geom, Geom::Step | Geom::Ecdf) {
                    let mut stepped = Vec::new();
                    let mut sl = Vec::new();
                    for k in 0..pts.len() {
                        if k > 0 {
                            stepped.push((pts[k].0, pts[k - 1].1));
                            sl.push(looks[k - 1].clone());
                        }
                        stepped.push(pts[k]);
                        sl.push(looks[k].clone());
                    }
                    pts = stepped;
                    looks = sl;
                }
                path(svg, c, &pts, &looks);
            }
        }
        Geom::Smooth => {
            let (Some(x), Some(y)) = (x, y) else { return };
            for mut g in group_rows(f, rows) {
                g.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
                let first = lk(g[0]);
                if let (Some(lo), Some(hi)) = (ymin, ymax) {
                    let mut poly: Vec<(f64, f64)> = g.iter().map(|&i| (x[i], hi[i])).collect();
                    poly.extend(g.iter().rev().map(|&i| (x[i], lo[i])));
                    let band = Look { color: None, ..first.clone() };
                    svg.polygon(&c.polygon(&poly), &fill_attr(band.fill.as_deref(), band.alpha));
                }
                let pts: Vec<(f64, f64)> = g.iter().map(|&i| (x[i], y[i])).collect();
                let line = Look { alpha: None, ..first };
                svg.polyline(&c.path(&pts), &line_attrs(&line));
            }
        }
        Geom::Area | Geom::Density | Geom::Ribbon => {
            let (Some(x), Some(lo), Some(hi)) = (x, ymin, ymax) else { return };
            for mut g in group_rows(f, rows) {
                g.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
                let lk0 = lk(g[0]);
                let upper: Vec<(f64, f64)> = g.iter().map(|&i| (x[i], hi[i])).collect();
                let lower: Vec<(f64, f64)> = g.iter().rev().map(|&i| (x[i], lo[i])).collect();
                let mut poly = upper.clone();
                poly.extend(&lower);
                svg.polygon(&c.polygon(&poly), &fill_attr(lk0.fill.as_deref(), lk0.alpha));
                if lk0.color.is_some() {
                    let outline = Look { alpha: None, ..lk0 };
                    svg.polyline(&c.path(&upper), &line_attrs(&outline));
                    if l.geom == Geom::Ribbon {
                        svg.polyline(&c.path(&lower), &line_attrs(&outline));
                    }
                }
            }
        }
        Geom::Bar | Geom::Col | Geom::Histogram | Geom::Tile | Geom::Rect | Geom::Bin2d => {
            let (Some(x0), Some(x1), Some(y0), Some(y1)) = (xmin, xmax, ymin, ymax) else { return };
            for &i in rows {
                svg.polygon(&c.rect(x0[i], x1[i], y0[i], y1[i]), &area_attrs(&lk(i)));
            }
        }
        Geom::Boxplot => boxplot(svg, c, l, rows, &lk),
        Geom::Violin => {
            let (Some(y), Some(x0), Some(x1), Some(vw)) = (y, xmin, xmax, col(f, "violinwidth")) else { return };
            for mut g in group_rows(f, rows) {
                g.sort_by(|&a, &b| y[a].total_cmp(&y[b]));
                let mid = |i: usize| (x0[i] + x1[i]) / 2.0;
                let half = |i: usize| (x1[i] - x0[i]) / 2.0 * vw[i];
                let mut poly: Vec<(f64, f64)> = g.iter().map(|&i| (mid(i) + half(i), y[i])).collect();
                poly.extend(g.iter().rev().map(|&i| (mid(i) - half(i), y[i])));
                svg.polygon(&c.polygon(&poly), &area_attrs(&lk(g[0])));
            }
        }
        Geom::Text | Geom::Label => {
            let (Some(x), Some(y), Some(lab)) = (x, y, f.cat("label")) else { return };
            for &i in rows {
                let lk = lk(i);
                let (px, py) = c.to_page(x[i], y[i]);
                let fs = lk.size * PT;
                if l.geom == Geom::Label {
                    let w = lab[i].chars().count() as f64 * fs * 0.6 + fs * 0.5;
                    let h = fs * 1.4;
                    let outline = Look { linewidth: 0.25, ..lk.clone() };
                    svg.raw(&format!(
                        r#"<rect x="{}" y="{}" width="{}" height="{}" rx="{}" {} {}/>"#,
                        n(px - w / 2.0),
                        n(py - h / 2.0),
                        n(w),
                        n(h),
                        n(fs * 0.25),
                        fill_attr(lk.fill.as_deref(), None),
                        stroke_attr(&outline, None)
                    ));
                }
                let color = lk.color.as_deref().unwrap_or(&theme.text);
                svg.text(
                    px,
                    py + fs * 0.35,
                    &lab[i],
                    &format!(r#"font-size="{}" text-anchor="middle" fill="{}"{}"#, n(fs), esc(color), opacity("fill-opacity", lk.alpha)),
                );
            }
        }
        Geom::Segment => {
            let (Some(x), Some(y), Some(xe), Some(ye)) = (x, y, col(f, "xend"), col(f, "yend")) else { return };
            for &i in rows {
                svg.polyline(&c.path(&[(x[i], y[i]), (xe[i], ye[i])]), &line_attrs(&lk(i)));
            }
        }
        Geom::HLine => {
            let Some(y) = y else { return };
            for &i in rows {
                let (a, b) = c.x.range;
                svg.polyline(&c.path(&[(a, y[i]), (b, y[i])]), &line_attrs(&lk(i)));
            }
        }
        Geom::VLine => {
            let Some(x) = x else { return };
            for &i in rows {
                let (a, b) = c.y.range;
                svg.polyline(&c.path(&[(x[i], a), (x[i], b)]), &line_attrs(&lk(i)));
            }
        }
        Geom::ABLine => {
            let (a, b) = c.x.range;
            let (s, k) = (l.params.slope, l.params.intercept);
            for &i in rows {
                svg.polyline(&c.path(&[(a, k + s * a), (b, k + s * b)]), &line_attrs(&lk(i)));
            }
        }
        Geom::ErrorBar => {
            let (Some(x0), Some(x1), Some(lo), Some(hi)) = (xmin, xmax, ymin, ymax) else { return };
            for &i in rows {
                let a = line_attrs(&lk(i));
                let xm = (x0[i] + x1[i]) / 2.0;
                svg.polyline(&c.path(&[(x0[i], hi[i]), (x1[i], hi[i])]), &a);
                svg.polyline(&c.path(&[(xm, lo[i]), (xm, hi[i])]), &a);
                svg.polyline(&c.path(&[(x0[i], lo[i]), (x1[i], lo[i])]), &a);
            }
        }
        Geom::LineRange | Geom::PointRange => {
            let (Some(x), Some(lo), Some(hi)) = (x, ymin, ymax) else { return };
            for &i in rows {
                let lk = lk(i);
                svg.polyline(&c.path(&[(x[i], lo[i]), (x[i], hi[i])]), &line_attrs(&lk));
                if l.geom == Geom::PointRange
                    && let Some(y) = y
                {
                    let (px, py) = c.to_page(x[i], y[i]);
                    // fatten = 4, as in ggplot.
                    point(svg, px, py, &Look { size: lk.size * 4.0, ..lk });
                }
            }
        }
        Geom::Crossbar => {
            let (Some(y), Some(x0), Some(x1), Some(lo), Some(hi)) = (y, xmin, xmax, ymin, ymax) else { return };
            for &i in rows {
                let lk = lk(i);
                svg.polygon(&c.rect(x0[i], x1[i], lo[i], hi[i]), &area_attrs(&lk));
                let fat = Look { linewidth: lk.linewidth * 2.5, alpha: None, ..lk };
                svg.polyline(&c.path(&[(x0[i], y[i]), (x1[i], y[i])]), &line_attrs(&fat));
            }
        }
        Geom::Rug => rug(svg, c, l, rows, &lk),
        _ => {}
    }
}

fn boxplot(svg: &mut Svg, c: &PanelCoord, l: &BuiltLayer, rows: &[usize], lk: &dyn Fn(usize) -> Look) {
    let f = &l.data;
    let get = |k: &str| col(f, k);
    let (Some(x0), Some(x1), Some(lo), Some(q1), Some(med), Some(q3), Some(hi)) =
        (get("xmin"), get("xmax"), get("ymin"), get("lower"), get("middle"), get("upper"), get("ymax"))
    else {
        return;
    };
    let outliers = f.list("outliers");
    for &i in rows {
        let lk = lk(i);
        let xm = (x0[i] + x1[i]) / 2.0;
        let whisker = line_attrs(&Look { alpha: None, ..lk.clone() });
        svg.polyline(&c.path(&[(xm, q3[i]), (xm, hi[i])]), &whisker);
        svg.polyline(&c.path(&[(xm, q1[i]), (xm, lo[i])]), &whisker);
        svg.polygon(&c.rect(x0[i], x1[i], q1[i], q3[i]), &area_attrs(&lk));
        let fat = Look { linewidth: lk.linewidth * 2.0, alpha: None, ..lk.clone() };
        svg.polyline(&c.path(&[(x0[i], med[i]), (x1[i], med[i])]), &line_attrs(&fat));
        if l.params.outliers
            && let Some(o) = outliers
        {
            let dot = Look { size: 1.5, alpha: None, fill: None, ..lk.clone() };
            for &v in &o[i] {
                let (px, py) = c.to_page(xm, v);
                point(svg, px, py, &dot);
            }
        }
    }
}

fn rug(svg: &mut Svg, c: &PanelCoord, l: &BuiltLayer, rows: &[usize], lk: &dyn Fn(usize) -> Look) {
    let Kind::Cartesian { flip } = c.kind else { return };
    let r = c.rect;
    let len = l.params.rug_length;
    let (w, h) = (r.x1 - r.x0, r.y1 - r.y0);
    for &i in rows {
        let a = line_attrs(&lk(i));
        if let Some(x) = l.data.num("x") {
            let (px, py) = c.to_page(x[i], c.y.range.0);
            if flip { svg.line(r.x0, py, r.x0 + len * w, py, &a) } else { svg.line(px, r.y1, px, r.y1 - len * h, &a) }
        }
        if let Some(y) = l.data.num("y") {
            let (px, py) = c.to_page(c.x.range.0, y[i]);
            if flip { svg.line(px, r.y1, px, r.y1 - len * h, &a) } else { svg.line(r.x0, py, r.x0 + len * w, py, &a) }
        }
    }
}

/// Draws a geom's legend key in the box (x, y, w, h).
pub(crate) fn key(svg: &mut Svg, geom: Geom, look: &Look, x: f64, y: f64, w: f64, h: f64) {
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let hline = |svg: &mut Svg, lk: &Look| svg.line(x + 1.0, cy, x + w - 1.0, cy, &format!("{} stroke-linecap=\"butt\"", stroke_attr(lk, lk.alpha)));
    match geom {
        g if is_point_like(g) => point(svg, cx, cy, look),
        Geom::Line | Geom::Path | Geom::Step | Geom::Freqpoly | Geom::Ecdf | Geom::Segment | Geom::HLine | Geom::ABLine | Geom::Rug => hline(svg, look),
        Geom::VLine | Geom::LineRange | Geom::ErrorBar => {
            svg.line(cx, y + 2.0, cx, y + h - 2.0, &stroke_attr(look, look.alpha));
        }
        Geom::PointRange => {
            svg.line(cx, y + 2.0, cx, y + h - 2.0, &stroke_attr(look, look.alpha));
            point(svg, cx, cy, &Look { size: look.size * 4.0, ..look.clone() });
        }
        Geom::Smooth => {
            if look.fill.is_some() {
                svg.rect(x, y, w, h, &fill_attr(look.fill.as_deref(), look.alpha));
            }
            hline(svg, &Look { alpha: None, ..look.clone() });
        }
        Geom::Boxplot | Geom::Crossbar => {
            let (bx, bw) = (x + w * 0.15, w * 0.7);
            let st = stroke_attr(&Look { alpha: None, ..look.clone() }, None);
            svg.line(cx, y + 1.0, cx, y + h - 1.0, &st);
            svg.rect(bx, y + h * 0.25, bw, h * 0.5, &area_attrs(look));
            svg.line(bx, cy, bx + bw, cy, &st);
        }
        Geom::Text | Geom::Label => {
            let fs = (look.size * PT).min(h);
            let color = look.color.as_deref().unwrap_or("#000000");
            svg.text(cx, cy + fs * 0.35, "a", &format!(r#"font-size="{}" font-weight="bold" text-anchor="middle" fill="{}""#, n(fs), esc(color)));
        }
        _ => {
            // Filled geoms: a square swatch, inset a little like ggplot's draw_key_polygon.
            svg.rect(x + 1.0, y + 1.0, w - 2.0, h - 2.0, &area_attrs(look));
        }
    }
}

/// Space a key needs (points grow with their size).
pub fn key_size(geom: Geom, look: &Look) -> f64 {
    let base: f64 = 17.0;
    match geom {
        g if is_point_like(g) => base.max(2.0 * point_radius(look.size) + 4.0),
        Geom::PointRange => base.max(2.0 * point_radius(look.size * 4.0) + 4.0),
        Geom::Text | Geom::Label => base.max(look.size * PT + 4.0),
        _ => base.max(line_px(look.linewidth) + 4.0),
    }
}
