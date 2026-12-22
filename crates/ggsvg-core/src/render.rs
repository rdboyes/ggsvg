//! Turns a built plot into SVG: page layout, panels, axes, strips, layers and legends.

use crate::build::{self, Built, PanelInfo};
use crate::coord::{Kind, PanelCoord};
use crate::draw;
use crate::guide;
use crate::scale::PosScale;
use crate::spec::{Coord, Theta};
use crate::svg::{Svg, esc, n};
use crate::{DataFrame, Element, Layout, LegendPosition, PlotSpec, Rect, Result};

const MARGIN: f64 = 16.0;
const SPACING: f64 = 8.0;

pub fn render(spec: &PlotSpec, df: &DataFrame) -> Result<String> {
    render_with_layout(spec, df).map(|(svg, _)| svg)
}

fn text_w(s: &str, fs: f64) -> f64 {
    s.chars().count() as f64 * fs * 0.6
}

/// Renders, also returning where each chart element was drawn.
pub fn render_with_layout(spec: &PlotSpec, df: &DataFrame) -> Result<(String, Layout)> {
    let b = build::build(spec, df)?;
    Ok(Renderer::new(spec, &b).run())
}

struct Renderer<'a> {
    spec: &'a PlotSpec,
    b: &'a Built,
    svg: Svg,
    regions: Vec<(Element, Rect)>,
    kind: Kind,
    /// Horizontal/vertical scales and titles on the page (swapped by coord_flip; theta/r for polar).
    h_scales: &'a [PosScale],
    v_scales: &'a [PosScale],
    h_free: bool,
    v_free: bool,
}

impl<'a> Renderer<'a> {
    fn new(spec: &'a PlotSpec, b: &'a Built) -> Self {
        let (kind, swap) = match spec.coord {
            Coord::Cartesian { flip, .. } => (Kind::Cartesian { flip }, flip),
            Coord::Polar { theta } => (Kind::Polar { theta_x: theta == Theta::X }, theta == Theta::Y),
        };
        let free = spec.facet.scales();
        let (h_scales, v_scales, h_free, v_free) = if swap {
            (&b.y_scales[..], &b.x_scales[..], free.free_y(), free.free_x())
        } else {
            (&b.x_scales[..], &b.y_scales[..], free.free_x(), free.free_y())
        };
        Self {
            spec,
            b,
            svg: Svg::new(spec.width, spec.height, &spec.theme.font_family),
            regions: Vec::new(),
            kind,
            h_scales,
            v_scales,
            h_free,
            v_free,
        }
    }

    fn scales_of(&self, p: &PanelInfo) -> (&'a PosScale, &'a PosScale) {
        (&self.b.x_scales[p.x_scale], &self.b.y_scales[p.y_scale])
    }

    /// Horizontal and vertical page scales of a panel.
    fn hv_of(&self, p: &PanelInfo) -> (&'a PosScale, &'a PosScale) {
        let (x, y) = self.scales_of(p);
        let swap = match self.kind {
            Kind::Cartesian { flip } => flip,
            Kind::Polar { theta_x } => !theta_x,
        };
        if swap { (y, x) } else { (x, y) }
    }

    fn run(mut self) -> (String, Layout) {
        let spec = self.spec;
        let t = &spec.theme;
        let fs = t.font_size;
        let (w, h) = (spec.width, spec.height);
        let polar = matches!(self.kind, Kind::Polar { .. });
        let swap = match self.kind {
            Kind::Cartesian { flip } => flip,
            Kind::Polar { theta_x } => !theta_x,
        };
        let (h_title, v_title) = if swap { (&self.b.y_title, &self.b.x_title) } else { (&self.b.x_title, &self.b.y_title) };

        self.svg.rect(0.0, 0.0, w, h, &format!(r#"fill="{}""#, esc(&t.background)));

        // Title block.
        let labels = &spec.labels;
        let title_fs = fs * t.title_scale;
        let title_h = if labels.title.is_empty() { 0.0 } else { title_fs + fs * 0.85 };
        let sub_fs = fs * 1.05;
        let sub_h = if labels.subtitle.is_empty() { 0.0 } else { sub_fs + fs * 0.8 };
        let cap_fs = fs * 0.85;
        let cap_h = if labels.caption.is_empty() { 0.0 } else { cap_fs + 8.0 };
        let head = MARGIN + title_h + sub_h;

        // Legends.
        let guides = guide::guides(spec, self.b);
        let pos = if guides.is_empty() { LegendPosition::None } else { t.legend };
        let vertical = pos.is_vertical();
        let (lw, lh) = if pos == LegendPosition::None { (0.0, 0.0) } else { guide::total_size(&guides, spec, self.b, vertical) };

        let (mut left, mut right, mut top, mut bottom) = (MARGIN, w - MARGIN, head, h - MARGIN - cap_h);
        match pos {
            LegendPosition::Right => right -= lw + 14.0,
            LegendPosition::Left => left += lw + 14.0,
            LegendPosition::Top => top += lh + 10.0,
            LegendPosition::Bottom => bottom -= lh + 10.0,
            LegendPosition::None => {}
        }
        let legend_box = (left, right, top, bottom);

        // Axis titles and tick label room.
        let axis_title_fs = fs * 1.05;
        let x_title_h = if h_title.is_empty() { 0.0 } else { axis_title_fs + 6.0 };
        let y_title_w = if v_title.is_empty() { 0.0 } else { axis_title_fs + 8.0 };
        left += y_title_w;
        bottom -= x_title_h;
        let x_labels_h = if polar { 0.0 } else { fs + 10.0 };
        let widest = self.v_scales.iter().flat_map(|s| s.labels.iter()).map(|l| text_w(l, fs)).fold(0.0, f64::max);
        let y_labels_w = widest + 10.0;
        let y_right = t.y_axis_right && !polar;

        // Facet grid geometry.
        let (nrow, ncol) = (self.b.nrow.max(1), self.b.ncol.max(1));
        let strip_h = fs * 1.6;
        let rows_with_strip: Vec<bool> = (0..nrow).map(|r| self.b.panels.iter().any(|p| p.row == r && p.strip_top.is_some())).collect();
        let strip_w = if self.b.panels.iter().any(|p| p.strip_right.is_some()) { strip_h } else { 0.0 };
        let row_extra = if self.h_free && !polar { x_labels_h } else { 0.0 };
        let col_extra = if self.v_free { y_labels_w } else { 0.0 };
        let grid_left = left + if y_right { 0.0 } else { y_labels_w };
        let grid_right = right - strip_w - if y_right { y_labels_w } else { 0.0 };
        let (grid_top, grid_bottom) = (top, bottom - x_labels_h);
        let n_strips = rows_with_strip.iter().filter(|s| **s).count() as f64;
        let mut pw = ((grid_right - grid_left - (ncol - 1) as f64 * (SPACING + col_extra)) / ncol as f64).max(10.0);
        let mut ph = ((grid_bottom - grid_top - n_strips * strip_h - (nrow - 1) as f64 * (SPACING + row_extra)) / nrow as f64).max(10.0);
        let aspect = match spec.coord {
            Coord::Polar { .. } => Some(1.0),
            Coord::Cartesian { ratio: Some(r), .. } => {
                let (hs, vs) = (&self.h_scales[0], &self.v_scales[0]);
                let (hspan, vspan) = (hs.range.1 - hs.range.0, vs.range.1 - vs.range.0);
                let r = if swap { 1.0 / r } else { r };
                (hspan > 0.0).then(|| r * vspan / hspan)
            }
            _ => None,
        };
        let (mut off_x, mut off_y) = (0.0, 0.0);
        if let Some(a) = aspect {
            if ph / pw > a {
                let nh = pw * a;
                off_y = (ph - nh) * nrow as f64 / 2.0;
                ph = nh;
            } else {
                let nw = ph / a;
                off_x = (pw - nw) * ncol as f64 / 2.0;
                pw = nw;
            }
        }
        let panel_rect = |row: usize, col: usize| {
            let x0 = grid_left + off_x + col as f64 * (pw + SPACING + col_extra);
            let mut y0 = grid_top + off_y;
            for &strip in &rows_with_strip[..row] {
                y0 += if strip { strip_h } else { 0.0 } + ph + SPACING + row_extra;
            }
            y0 += if rows_with_strip[row] { strip_h } else { 0.0 };
            Rect::new(x0, y0, x0 + pw, y0 + ph)
        };

        // Titles.
        if !labels.title.is_empty() {
            let weight = if t.title_bold { "bold" } else { "normal" };
            self.svg.text(
                grid_left,
                MARGIN + title_fs * 0.963,
                &labels.title,
                &format!(r#"font-size="{}" font-weight="{weight}" fill="{}""#, n(title_fs), esc(&t.text)),
            );
        }
        if !labels.subtitle.is_empty() {
            self.svg.text(grid_left, MARGIN + title_h + sub_fs, &labels.subtitle, &format!(r#"font-size="{}" fill="{}""#, n(sub_fs), esc(&t.subtle_text)));
            self.regions.push((Element::Subtitle, Rect::new(0.0, MARGIN + title_h, w, head)));
        }
        if !labels.caption.is_empty() {
            self.svg.text(
                grid_right + strip_w + if y_right { y_labels_w } else { 0.0 },
                h - MARGIN,
                &labels.caption,
                &format!(r#"font-size="{}" fill="{}" text-anchor="end""#, n(cap_fs), esc(&t.subtle_text)),
            );
            self.regions.push((Element::Caption, Rect::new(0.0, h - MARGIN - cap_h, w, h)));
        }

        // Panels.
        let panels = self.b.panels.clone();
        let mut drawn: Vec<(usize, Rect)> = Vec::new();
        for (k, p) in panels.iter().enumerate() {
            let rect = panel_rect(p.row, p.col);
            drawn.push((k, rect));
            self.panel(k, p, rect);
        }
        // Axes, strips and their hit regions (after all panels, so they sit on top).
        let mut x_axis_regions = Vec::new();
        let mut y_axis_regions = Vec::new();
        for &(k, rect) in &drawn {
            let p = &panels[k];
            let below_empty = !panels.iter().any(|q| q.col == p.col && q.row == p.row + 1);
            if polar {
                self.polar_axes(p, rect);
                if p.col == 0 || self.v_free {
                    y_axis_regions.push(Rect::new(rect.x0 - y_labels_w, rect.y0, rect.x0 + pw * 0.1, rect.y1));
                }
                if below_empty {
                    x_axis_regions.push(Rect::new(rect.x0, rect.y1 - ph * 0.1, rect.x1, rect.y1 + x_labels_h));
                }
            } else {
                if below_empty || self.h_free {
                    self.h_axis(p, rect);
                    x_axis_regions.push(Rect::new(rect.x0, rect.y1, rect.x1, rect.y1 + x_labels_h));
                }
                let first = if y_right { p.col == ncol - 1 || !panels.iter().any(|q| q.row == p.row && q.col == p.col + 1) } else { p.col == 0 };
                if first || self.v_free {
                    self.v_axis(p, rect, y_right && !self.v_free);
                    let r = if y_right && !self.v_free {
                        Rect::new(rect.x1, rect.y0, rect.x1 + y_labels_w, rect.y1)
                    } else {
                        Rect::new(rect.x0 - y_labels_w, rect.y0, rect.x0, rect.y1)
                    };
                    y_axis_regions.push(r);
                }
            }
            self.strips(p, rect, strip_h);
        }

        // Axis titles.
        let title_attr = format!(r#"font-size="{}" fill="{}" text-anchor="middle""#, n(axis_title_fs), esc(&t.text));
        let grid_mid_x = (grid_left + grid_right) / 2.0;
        let grid_mid_y = (grid_top + grid_bottom) / 2.0;
        if !h_title.is_empty() {
            self.svg.text(grid_mid_x, bottom + axis_title_fs, h_title, &title_attr);
            x_axis_regions.push(Rect::new(grid_left, bottom, grid_right, bottom + x_title_h + 2.0));
        }
        if !v_title.is_empty() {
            let cx = left - y_title_w + axis_title_fs;
            self.svg.text(cx, grid_mid_y, v_title, &format!(r#"{title_attr} transform="rotate(-90 {} {})""#, n(cx), n(grid_mid_y)));
            y_axis_regions.push(Rect::new(left - y_title_w, grid_top, left, grid_bottom));
        }

        // Legend.
        let mut legend_rect = None;
        if pos != LegendPosition::None {
            // Center on the plotting region (panels, axes and axis titles; not the title or caption).
            let (l0, r0, t0, b0) = legend_box;
            let mid_y = (t0 + ((b0 - t0) - lh) / 2.0).max(head);
            let mid_x = (l0 + ((r0 - l0) - lw) / 2.0).max(MARGIN);
            let (lx, ly) = match pos {
                LegendPosition::Right => (r0 + 14.0, mid_y),
                LegendPosition::Left => (MARGIN, mid_y),
                // Top stays left-aligned with the panels, as the news and finance styles want.
                LegendPosition::Top => (grid_left.max(l0), t0 - lh - 10.0),
                LegendPosition::Bottom => (mid_x, b0 + 10.0),
                LegendPosition::None => unreachable!(),
            };
            guide::draw_all(&mut self.svg, &guides, spec, self.b, vertical, lx, ly);
            legend_rect = Some(Rect::new(lx - 4.0, ly - 4.0, lx + lw + 4.0, ly + lh + 4.0));
        }

        // Hit regions, in priority order.
        let mut regions = Vec::new();
        if let Some(r) = legend_rect {
            regions.push((Element::Legend, r));
        }
        regions.extend(self.regions.iter().filter(|(e, _)| *e == Element::Strip).cloned());
        regions.push((Element::Title, Rect::new(0.0, 0.0, w, (MARGIN + title_h).max(28.0).min(grid_top))));
        regions.extend(self.regions.iter().filter(|(e, _)| matches!(e, Element::Subtitle | Element::Caption)).cloned());
        regions.extend(x_axis_regions.into_iter().map(|r| (Element::XAxis, r)));
        regions.extend(y_axis_regions.into_iter().map(|r| (Element::YAxis, r)));
        regions.extend(drawn.iter().map(|(_, r)| (Element::Panel, *r)));
        (self.svg.finish(), Layout { regions })
    }

    fn coord(&self, p: &PanelInfo, rect: Rect) -> PanelCoord<'a> {
        let (x, y) = self.scales_of(p);
        PanelCoord { rect, x, y, kind: self.kind }
    }

    fn panel(&mut self, k: usize, p: &PanelInfo, rect: Rect) {
        let t = &self.spec.theme;
        let c = self.coord(p, rect);
        let (hs, vs) = self.hv_of(p);
        if c.is_polar() {
            let (cx, cy) = c.center();
            self.svg.rect(rect.x0, rect.y0, rect.x1 - rect.x0, rect.y1 - rect.y0, &format!(r#"fill="{}""#, esc(&t.panel_background)));
            if let Some(grid) = &t.grid {
                let a = format!(r#"fill="none" stroke="{}" stroke-width="1""#, esc(grid));
                let (theta, r) = c.polar_scales();
                for &v in &r.breaks {
                    let rr = r.norm(v) * c.radius();
                    if rr > 0.0 {
                        self.svg.circle(cx, cy, rr, &a);
                    }
                }
                for &v in &theta.breaks {
                    let (px, py) = c.polar_point(theta.norm(v), 1.0);
                    self.svg.line(cx, cy, px, py, &a);
                }
            }
        } else {
            self.svg.rect(rect.x0, rect.y0, rect.x1 - rect.x0, rect.y1 - rect.y0, &format!(r#"fill="{}""#, esc(&t.panel_background)));
            if let Some(grid) = &t.grid {
                let a = format!(r#"stroke="{}" stroke-width="1""#, esc(grid));
                self.svg.open(r#"g class="grid""#);
                if t.grid_x {
                    for &v in &hs.breaks {
                        let x = rect.x0 + hs.norm(v) * (rect.x1 - rect.x0);
                        self.svg.line(x, rect.y0, x, rect.y1, &a);
                    }
                }
                if t.grid_y {
                    for &v in &vs.breaks {
                        let y = rect.y1 - vs.norm(v) * (rect.y1 - rect.y0);
                        self.svg.line(rect.x0, y, rect.x1, y, &a);
                    }
                }
                self.svg.close("g");
            }
        }
        let clip = format!("ggsvg-clip-{k}");
        self.svg.raw(&format!(
            r#"<defs><clipPath id="{clip}"><rect x="{}" y="{}" width="{}" height="{}"/></clipPath></defs>"#,
            n(rect.x0),
            n(rect.y0),
            n(rect.x1 - rect.x0),
            n(rect.y1 - rect.y0)
        ));
        self.svg.open(&format!(r#"g clip-path="url(#{clip})""#));
        for l in &self.b.layers {
            let rows: Vec<usize> = (0..l.data.n).filter(|&i| l.data.panel[i] == k).collect();
            draw::layer(&mut self.svg, &c, l, &rows, t);
        }
        self.svg.close("g");
        if let Some(border) = &t.panel_border {
            self.svg.rect(rect.x0, rect.y0, rect.x1 - rect.x0, rect.y1 - rect.y0, &format!(r#"fill="none" stroke="{}""#, esc(border)));
        }
    }

    fn label_attr(&self) -> String {
        let t = &self.spec.theme;
        format!(r#"font-size="{}" fill="{}""#, n(t.font_size), esc(&t.subtle_text))
    }

    fn h_axis(&mut self, p: &PanelInfo, rect: Rect) {
        let t = &self.spec.theme;
        let (hs, _) = self.hv_of(p);
        if let Some(axis) = &t.axis_line {
            self.svg.line(rect.x0, rect.y1, rect.x1, rect.y1, &format!(r#"stroke="{}" stroke-width="{}""#, esc(axis), n(t.axis_line_width)));
            if t.ticks {
                for &v in &hs.breaks {
                    let x = rect.x0 + hs.norm(v) * (rect.x1 - rect.x0);
                    self.svg.line(x, rect.y1, x, rect.y1 + 4.0, &format!(r#"stroke="{}" stroke-width="1""#, esc(axis)));
                }
            }
        }
        let label = self.label_attr();
        self.svg.open(r#"g class="axis-x" text-anchor="middle""#);
        for (&v, s) in hs.breaks.iter().zip(&hs.labels) {
            let x = rect.x0 + hs.norm(v) * (rect.x1 - rect.x0);
            self.svg.text(x, rect.y1 + 6.0 + t.font_size, s, &label);
        }
        self.svg.close("g");
    }

    fn v_axis(&mut self, p: &PanelInfo, rect: Rect, right: bool) {
        let t = &self.spec.theme;
        let (_, vs) = self.hv_of(p);
        let (ax, dir) = if right { (rect.x1, 1.0) } else { (rect.x0, -1.0) };
        if let Some(axis) = &t.axis_line
            && t.y_axis_line
        {
            self.svg.line(ax, rect.y0, ax, rect.y1, &format!(r#"stroke="{}" stroke-width="{}""#, esc(axis), n(t.axis_line_width)));
            if t.ticks {
                for &v in &vs.breaks {
                    let y = rect.y1 - vs.norm(v) * (rect.y1 - rect.y0);
                    self.svg.line(ax + 4.0 * dir, y, ax, y, &format!(r#"stroke="{}" stroke-width="1""#, esc(axis)));
                }
            }
        }
        let label = self.label_attr();
        let anchor = if right { "start" } else { "end" };
        self.svg.open(&format!(r#"g class="axis-y" text-anchor="{anchor}""#));
        for (&v, s) in vs.breaks.iter().zip(&vs.labels) {
            let y = rect.y1 - vs.norm(v) * (rect.y1 - rect.y0);
            self.svg.text(ax + 7.0 * dir, y + t.font_size * 0.35, s, &label);
        }
        self.svg.close("g");
    }

    fn polar_axes(&mut self, p: &PanelInfo, rect: Rect) {
        let fs = self.spec.theme.font_size;
        let c = self.coord(p, rect);
        let (theta, r) = c.polar_scales();
        let label = self.label_attr();
        let (cx, cy) = c.center();
        for (&v, s) in theta.breaks.iter().zip(&theta.labels) {
            let tn = theta.norm(v);
            // Skip a label at 1.0 that would sit on top of the one at 0.
            if tn > 0.999 && theta.breaks.iter().any(|&b| theta.norm(b) < 0.001) {
                continue;
            }
            let (px, py) = c.polar_point(tn, 1.0);
            let (dx, dy) = (px - cx, py - cy);
            let d = (dx * dx + dy * dy).sqrt().max(1e-9);
            let anchor = if dx.abs() < d * 0.2 { "middle" } else if dx > 0.0 { "start" } else { "end" };
            self.svg.text(px + dx / d * 6.0, py + dy / d * 6.0 + fs * 0.35, s, &format!(r#"{label} text-anchor="{anchor}""#));
        }
        self.svg.open(r#"g class="axis-y" text-anchor="end""#);
        for (&v, s) in r.breaks.iter().zip(&r.labels) {
            let y = cy - r.norm(v) * c.radius();
            self.svg.text(rect.x0 - 6.0, y + fs * 0.35, s, &label);
        }
        self.svg.close("g");
    }

    fn strips(&mut self, p: &PanelInfo, rect: Rect, strip_h: f64) {
        let t = &self.spec.theme;
        let fs = t.font_size;
        let bg = if t.dark { "#2c2e33" } else { "#d9d9d6" };
        let bg = if t.name == "Gray" { "#d4d4d1" } else { bg };
        let attr = format!(r#"font-size="{}" fill="{}" text-anchor="middle""#, n(fs * 0.9), esc(&t.text));
        if let Some(s) = &p.strip_top {
            let r = Rect::new(rect.x0, rect.y0 - strip_h, rect.x1, rect.y0);
            self.svg.rect(r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0, &format!(r#"fill="{bg}""#));
            self.svg.text((r.x0 + r.x1) / 2.0, r.y0 + strip_h / 2.0 + fs * 0.32, s, &attr);
            self.regions.push((Element::Strip, r));
        }
        if let Some(s) = &p.strip_right {
            let r = Rect::new(rect.x1, rect.y0, rect.x1 + strip_h, rect.y1);
            self.svg.rect(r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0, &format!(r#"fill="{bg}""#));
            let (cx, cy) = ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0);
            self.svg.text(cx + fs * 0.32, cy, s, &format!(r#"{attr} transform="rotate(90 {} {})""#, n(cx + fs * 0.32), n(cy)));
            self.regions.push((Element::Strip, r));
        }
    }
}
