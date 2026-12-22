use crate::scale::{self, LinearScale};
use crate::svg::{Svg, esc, n};
use crate::geom::{self, histogram::Hist};
use crate::mapping;
use crate::{DataFrame, Geom, PlotSpec, Result, Theme, legend};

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
    let title_h = if spec.title.is_empty() { 0.0 } else { fs * 2.2 };
    let y_ticks = scale::ticks(y_dom, TICK_TARGET_Y);
    let y_step = scale::nice_step(y_dom.1 - y_dom.0, TICK_TARGET_Y);
    let y_labels: Vec<String> = y_ticks.iter().map(|&v| scale::format_tick(v, y_step)).collect();
    let widest = y_labels.iter().map(|s| s.chars().count()).max().unwrap_or(1) as f64;
    let legend_w = legend::width(&resolved, fs);
    let panel = Panel {
        left: 16.0 + fs * 1.4 + widest * fs * 0.6 + 8.0,
        top: 16.0 + title_h,
        right: spec.width - 20.0 - legend_w,
        bottom: spec.height - (16.0 + fs * 1.4 + fs + 10.0),
    };

    let mut ctx = Ctx {
        svg: Svg::new(spec.width, spec.height, &theme.font_family),
        theme,
        x: LinearScale { domain: x_dom, range: (panel.left, panel.right) },
        y: LinearScale { domain: y_dom, range: (panel.bottom, panel.top) },
    };

    ctx.svg.rect(0.0, 0.0, spec.width, spec.height, &format!(r#"fill="{}""#, esc(&theme.background)));
    if !spec.title.is_empty() {
        ctx.svg.text(
            panel.left,
            16.0 + fs * 1.3,
            &spec.title,
            &format!(r#"font-size="{}" font-weight="bold" fill="{}""#, n(fs * 1.35), esc(&theme.text)),
        );
    }
    draw_panel(&mut ctx, panel, &y_ticks, &y_labels, x_dom);

    match spec.geom {
        Geom::Point => geom::point::draw(&mut ctx, rows),
        Geom::Line => geom::line::draw(&mut ctx, &resolved, spec.constants.line_width, spec.constants.alpha),
        Geom::Histogram => geom::histogram::draw(&mut ctx, &resolved, hist.as_ref().unwrap(), spec.constants.alpha),
    }

    let x_label = spec.x_label.as_deref().unwrap_or(x_name);
    let y_label = spec.y_label.as_deref().unwrap_or(y_name);
    draw_axis_titles(&mut ctx, panel, spec, x_label, y_label);
    legend::draw(&mut ctx, &resolved, spec.geom, panel.right, panel.top);
    Ok(ctx.svg.finish())
}

fn draw_panel(ctx: &mut Ctx, p: Panel, y_ticks: &[f64], y_labels: &[String], x_dom: (f64, f64)) {
    let t = ctx.theme;
    let fs = t.font_size;
    ctx.svg.rect(p.left, p.top, p.right - p.left, p.bottom - p.top, &format!(r#"fill="{}""#, esc(&t.panel_background)));

    let x_ticks = scale::ticks(x_dom, TICK_TARGET_X);
    let x_step = scale::nice_step(x_dom.1 - x_dom.0, TICK_TARGET_X);

    if let Some(grid) = &t.grid {
        let a = format!(r#"stroke="{}" stroke-width="1""#, esc(grid));
        ctx.svg.open(r#"g class="grid""#);
        for &v in &x_ticks {
            let x = ctx.x.map(v);
            ctx.svg.line(x, p.top, x, p.bottom, &a);
        }
        for &v in y_ticks {
            let y = ctx.y.map(v);
            ctx.svg.line(p.left, y, p.right, y, &a);
        }
        ctx.svg.close("g");
    }
    if let Some(border) = &t.panel_border {
        ctx.svg.rect(p.left, p.top, p.right - p.left, p.bottom - p.top, &format!(r#"fill="none" stroke="{}""#, esc(border)));
    }
    if let Some(axis) = &t.axis_line {
        let a = format!(r#"stroke="{}" stroke-width="1""#, esc(axis));
        ctx.svg.line(p.left, p.bottom, p.right, p.bottom, &a);
        ctx.svg.line(p.left, p.top, p.left, p.bottom, &a);
        for &v in &x_ticks {
            let x = ctx.x.map(v);
            ctx.svg.line(x, p.bottom, x, p.bottom + 4.0, &a);
        }
        for &v in y_ticks {
            let y = ctx.y.map(v);
            ctx.svg.line(p.left - 4.0, y, p.left, y, &a);
        }
    }

    let label = format!(r#"font-size="{}" fill="{}""#, n(fs), esc(&t.subtle_text));
    ctx.svg.open(r#"g class="axis-x" text-anchor="middle""#);
    for &v in &x_ticks {
        ctx.svg.text(ctx.x.map(v), p.bottom + 6.0 + fs, &scale::format_tick(v, x_step), &label);
    }
    ctx.svg.close("g");
    ctx.svg.open(r#"g class="axis-y" text-anchor="end""#);
    for (&v, s) in y_ticks.iter().zip(y_labels) {
        ctx.svg.text(p.left - 7.0, ctx.y.map(v) + fs * 0.35, s, &label);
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
