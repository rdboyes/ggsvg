use crate::scale::{self, LinearScale};
use crate::svg::{Svg, esc, n};
use crate::geom::{self, histogram::Hist};
use crate::mapping;
use crate::{DataFrame, Element, Geom, Layout, LegendPosition, PlotSpec, Rect, Result, Theme, legend};

/// Shared state handed to geoms while drawing.
pub struct Ctx<'a> {
    pub svg: Svg,
    pub theme: &'a Theme,
    pub x: LinearScale,
    pub y: LinearScale,
}

/// The plotting area inside the margins.
#[derive(Debug, Clone, Copy)]
struct Panel {
    left: f64,
    top: f64,
    right: f64,
    bottom: f64,
}

const TICK_TARGET_X: usize = 6;
const TICK_TARGET_Y: usize = 5;

pub fn render(spec: &PlotSpec, df: &DataFrame) -> Result<String> {
    render_with_layout(spec, df).map(|(svg, _)| svg)
}

/// Renders, also returning where each chart element was drawn.
pub fn render_with_layout(spec: &PlotSpec, df: &DataFrame) -> Result<(String, Layout)> {
    let theme = &spec.theme;
    let resolved = mapping::resolve(spec, df)?;
    let rows = &resolved.rows;
    let x_name = spec.aes.x.as_deref().unwrap_or_default();

    let hist = (spec.geom == Geom::Histogram).then(|| {
        let groups = match &resolved.color {
            mapping::ColorScale::Categorical { levels, .. } => levels.len(),
            _ => 1,
        };
        Hist::compute(&rows.x, &rows.group, groups, spec.constants.bins)
    });
    let (x_dom, y_dom, y_name) = match &hist {
        Some(h) => (scale::expand(h.x_extent(), 0.02), (0.0, h.max_total().max(1) as f64 * 1.05), "count"),
        None => (
            scale::expand(scale::extent(rows.x.iter().copied()).unwrap(), 0.04),
            scale::expand(scale::extent(rows.y.iter().copied()).unwrap(), 0.04),
            spec.aes.y.as_deref().unwrap_or_default(),
        ),
    };

    let fs = theme.font_size;
    let title_fs = fs * theme.title_scale;
    let title_h = if spec.title.is_empty() { 0.0 } else { title_fs + fs * 0.85 };
    let y_ticks = scale::ticks(y_dom, TICK_TARGET_Y);
    let y_step = scale::nice_step(y_dom.1 - y_dom.0, TICK_TARGET_Y);
    let y_labels: Vec<String> = y_ticks.iter().map(|&v| scale::format_tick(v, y_step)).collect();
    let widest = y_labels.iter().map(|s| s.chars().count()).max().unwrap_or(1) as f64;
    let y_labels_w = widest * fs * 0.6 + 8.0;
    let legend_w = match theme.legend {
        LegendPosition::Right => legend::right_width(&resolved, theme),
        LegendPosition::Top => 0.0,
    };
    let (left_labels_w, right_labels_w) = if theme.y_axis_right { (0.0, y_labels_w) } else { (y_labels_w, 0.0) };
    let mut panel = Panel {
        left: 16.0 + fs * 1.4 + left_labels_w + if theme.y_axis_right { 8.0 } else { 0.0 },
        top: 16.0 + title_h,
        right: spec.width - 20.0 - legend_w - right_labels_w,
        bottom: spec.height - (16.0 + fs * 1.4 + fs + 10.0),
    };
    let legend_top = panel.top;
    let mut legend_h = 0.0;
    if theme.legend == LegendPosition::Top {
        legend_h = legend::top_height(&resolved, theme, spec.geom, panel.left, spec.width - 20.0);
        if legend_h > 0.0 {
            panel.top += legend_h + 6.0;
        }
    }

    let mut ctx = Ctx {
        svg: Svg::new(spec.width, spec.height, &theme.font_family),
        theme,
        x: LinearScale { domain: x_dom, range: (panel.left, panel.right) },
        y: LinearScale { domain: y_dom, range: (panel.bottom, panel.top) },
    };

    ctx.svg.rect(0.0, 0.0, spec.width, spec.height, &format!(r#"fill="{}""#, esc(&theme.background)));
    if !spec.title.is_empty() {
        let weight = if theme.title_bold { "bold" } else { "normal" };
        ctx.svg.text(
            panel.left,
            16.0 + title_fs * 0.963,
            &spec.title,
            &format!(r#"font-size="{}" font-weight="{weight}" fill="{}""#, n(title_fs), esc(&theme.text)),
        );
    }
    draw_panel(&mut ctx, panel, &y_ticks, x_dom);

    match spec.geom {
        Geom::Point => geom::point::draw(&mut ctx, rows),
        Geom::Line => geom::line::draw(&mut ctx, &resolved, spec.constants.line_width, spec.constants.alpha),
        Geom::Histogram => geom::histogram::draw(&mut ctx, &resolved, hist.as_ref().unwrap(), spec.constants.alpha),
    }

    draw_axes(&mut ctx, panel, &y_ticks, &y_labels, x_dom);

    let x_label = spec.x_label.as_deref().unwrap_or(x_name);
    let y_label = spec.y_label.as_deref().unwrap_or(y_name);
    draw_axis_titles(&mut ctx, panel, spec, x_label, y_label);
    let legend_rect = match theme.legend {
        LegendPosition::Right => {
            let left = panel.right + right_labels_w;
            let h = legend::draw_right(&mut ctx.svg, &resolved, theme, spec.geom, left, panel.top);
            (h > 0.0).then(|| Rect::new(left, panel.top, spec.width, panel.top + h))
        }
        LegendPosition::Top => {
            legend::draw_top(&mut ctx.svg, &resolved, theme, spec.geom, panel.left, legend_top, spec.width - 20.0);
            (legend_h > 0.0).then(|| Rect::new(panel.left, legend_top, spec.width - 20.0, legend_top + legend_h))
        }
    };

    let mut regions = Vec::new();
    if let Some(r) = legend_rect {
        regions.push((Element::Legend, r));
    }
    // The strip above the panel (or above a top legend) is the title's, even when the title is empty.
    regions.push((Element::Title, Rect::new(0.0, 0.0, spec.width, legend_top.max(28.0).min(panel.top))));
    regions.push((Element::XAxis, Rect::new(panel.left, panel.bottom, panel.right, spec.height)));
    regions.push((Element::YAxis, Rect::new(0.0, panel.top, panel.left, panel.bottom)));
    if theme.y_axis_right {
        regions.push((Element::YAxis, Rect::new(panel.right, panel.top, panel.right + right_labels_w, panel.bottom)));
    }
    regions.push((Element::Panel, Rect::new(panel.left, panel.top, panel.right, panel.bottom)));
    Ok((ctx.svg.finish(), Layout { regions }))
}

/// Panel background and gridlines.
fn draw_panel(ctx: &mut Ctx, p: Panel, y_ticks: &[f64], x_dom: (f64, f64)) {
    let t = ctx.theme;
    ctx.svg.rect(p.left, p.top, p.right - p.left, p.bottom - p.top, &format!(r#"fill="{}""#, esc(&t.panel_background)));

    let x_ticks = scale::ticks(x_dom, TICK_TARGET_X);

    if let Some(grid) = &t.grid {
        let a = format!(r#"stroke="{}" stroke-width="1""#, esc(grid));
        ctx.svg.open(r#"g class="grid""#);
        if t.grid_x {
            for &v in &x_ticks {
                let x = ctx.x.map(v);
                ctx.svg.line(x, p.top, x, p.bottom, &a);
            }
        }
        if t.grid_y {
            for &v in y_ticks {
                let y = ctx.y.map(v);
                ctx.svg.line(p.left, y, p.right, y, &a);
            }
        }
        ctx.svg.close("g");
    }
}

/// Panel border, axis lines, ticks and tick labels — drawn after the data so they sit on top.
fn draw_axes(ctx: &mut Ctx, p: Panel, y_ticks: &[f64], y_labels: &[String], x_dom: (f64, f64)) {
    let t = ctx.theme;
    let fs = t.font_size;
    let x_ticks = scale::ticks(x_dom, TICK_TARGET_X);
    let x_step = scale::nice_step(x_dom.1 - x_dom.0, TICK_TARGET_X);
    if let Some(border) = &t.panel_border {
        ctx.svg.rect(p.left, p.top, p.right - p.left, p.bottom - p.top, &format!(r#"fill="none" stroke="{}""#, esc(border)));
    }
    // Which side the y axis sits on, and which way its ticks point.
    let (y_axis_x, tick_dir) = if t.y_axis_right { (p.right, 1.0) } else { (p.left, -1.0) };
    if let Some(axis) = &t.axis_line {
        let a = format!(r#"stroke="{}" stroke-width="{}""#, esc(axis), n(t.axis_line_width));
        ctx.svg.line(p.left, p.bottom, p.right, p.bottom, &a);
        if t.y_axis_line {
            ctx.svg.line(y_axis_x, p.top, y_axis_x, p.bottom, &a);
        }
        if t.ticks {
            let thin = format!(r#"stroke="{}" stroke-width="1""#, esc(axis));
            for &v in &x_ticks {
                let x = ctx.x.map(v);
                ctx.svg.line(x, p.bottom, x, p.bottom + 4.0, &thin);
            }
            if t.y_axis_line {
                for &v in y_ticks {
                    let y = ctx.y.map(v);
                    ctx.svg.line(y_axis_x + 4.0 * tick_dir, y, y_axis_x, y, &thin);
                }
            }
        }
    }

    let label = format!(r#"font-size="{}" fill="{}""#, n(fs), esc(&t.subtle_text));
    ctx.svg.open(r#"g class="axis-x" text-anchor="middle""#);
    for &v in &x_ticks {
        ctx.svg.text(ctx.x.map(v), p.bottom + 6.0 + fs, &scale::format_tick(v, x_step), &label);
    }
    ctx.svg.close("g");
    let anchor = if t.y_axis_right { "start" } else { "end" };
    ctx.svg.open(&format!(r#"g class="axis-y" text-anchor="{anchor}""#));
    for (&v, s) in y_ticks.iter().zip(y_labels) {
        ctx.svg.text(y_axis_x + 7.0 * tick_dir, ctx.y.map(v) + fs * 0.35, s, &label);
    }
    ctx.svg.close("g");
}

fn draw_axis_titles(ctx: &mut Ctx, p: Panel, spec: &PlotSpec, x_label: &str, y_label: &str) {
    let t = ctx.theme;
    let fs = t.font_size;
    let a = format!(r#"font-size="{}" fill="{}" text-anchor="middle""#, n(fs * 1.05), esc(&t.text));
    ctx.svg.text((p.left + p.right) / 2.0, spec.height - 14.0, x_label, &a);
    let (cx, cy) = (16.0 + fs, (p.top + p.bottom) / 2.0);
    ctx.svg.text(cx, cy, y_label, &format!(r#"{a} transform="rotate(-90 {cx} {cy})""#));
}
