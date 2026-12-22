//! Statistical transformations (ggplot's `stat_*`), computed per facet panel and group.

pub mod math;
mod smooth;

use crate::frame::{Frame, Vals};
use crate::spec::{BinY, Geom, Params, Stat};
use math::*;

/// What a stat needs to know besides the layer's rows.
pub struct StatCtx<'a> {
    pub geom: Geom,
    pub params: &'a Params,
    /// Range of the x/y scales (transformed units) for each panel, from the data before the stat.
    pub x_range: &'a dyn Fn(usize) -> (f64, f64),
    pub y_range: &'a dyn Fn(usize) -> (f64, f64),
    /// Resolution of x across the whole layer (1 for a discrete x).
    pub x_res: f64,
}

pub fn compute(stat: Stat, data: &Frame, ctx: &StatCtx) -> Frame {
    match stat {
        Stat::Identity => data.clone(),
        Stat::Sum => per_panel(data, |rows, panel| sum(data, rows, panel)),
        Stat::Align => per_panel(data, |rows, _| align(data, rows)),
        _ => {
            let mut out = Frame::new(0);
            for ((panel, group), rows) in data.split() {
                let mut f = match stat {
                    Stat::Bin => bin(data, &rows, ctx, panel),
                    Stat::Count => count(data, &rows, ctx),
                    Stat::Density => density(data, &rows, ctx, panel),
                    Stat::Boxplot => boxplot(data, &rows, ctx),
                    Stat::YDensity => ydensity(data, &rows, ctx),
                    Stat::Smooth => smooth::smooth(data, &rows, ctx),
                    Stat::Bin2d => bin2d(data, &rows, ctx, panel),
                    Stat::Summary => summary(data, &rows),
                    Stat::Ecdf => ecdf(data, &rows),
                    Stat::Qq => qq(data, &rows),
                    Stat::Identity | Stat::Sum | Stat::Align => unreachable!(),
                };
                f.group = vec![group; f.n];
                f.panel = vec![panel; f.n];
                f.carry_constants(data, &rows, &["x", "y", "weight", "label"]);
                out.append(f);
            }
            if stat == Stat::YDensity {
                violin_widths(&mut out);
            }
            out
        }
    }
}

fn per_panel(data: &Frame, f: impl Fn(&[usize], usize) -> Frame) -> Frame {
    let mut out = Frame::new(0);
    for (panel, rows) in data.split_panels() {
        out.append(f(&rows, panel));
    }
    out
}

fn col(data: &Frame, name: &str, rows: &[usize]) -> Vec<f64> {
    data.num(name).map_or_else(Vec::new, |v| rows.iter().map(|&i| v[i]).collect())
}

fn weights(data: &Frame, rows: &[usize]) -> Option<Vec<f64>> {
    data.num("weight").map(|w| rows.iter().map(|&i| if w[i].is_finite() { w[i] } else { 0.0 }).collect())
}

/// ggplot's bin breaks for `bins` bins (or `binwidth`) over `range`, boundary at half a bin width.
pub fn bin_breaks(range: (f64, f64), bins: usize, binwidth: Option<f64>) -> Vec<f64> {
    let (lo, hi) = range;
    let span = hi - lo;
    let width = match binwidth {
        Some(w) if w > 0.0 => w,
        _ if bins <= 1 || span <= 0.0 => span.max(1e-9).max(if span <= 0.0 { 1.0 } else { 0.0 }),
        _ => span / (bins - 1) as f64,
    };
    let boundary = width / 2.0;
    let shift = ((lo - boundary) / width).floor();
    let origin = boundary + shift * width;
    let max_x = hi + (1.0 - 1e-8) * width;
    let mut breaks = Vec::new();
    let mut b = origin;
    let mut i = 0.0;
    while b <= max_x + 1e-12 && breaks.len() < 100_000 {
        breaks.push(b);
        i += 1.0;
        b = origin + i * width;
    }
    if breaks.len() == 1 {
        breaks.push(origin + width);
    }
    breaks
}

/// Index of the right-closed bin containing x (the first bin also includes its left edge).
fn bin_index(breaks: &[f64], x: f64) -> Option<usize> {
    let fuzz = 1e-8 * (breaks[1] - breaks[0]);
    if x < breaks[0] - fuzz || x > breaks[breaks.len() - 1] + fuzz {
        return None;
    }
    let i = breaks.partition_point(|&b| b < x - fuzz);
    Some(i.saturating_sub(1).min(breaks.len() - 2))
}

fn bin(data: &Frame, rows: &[usize], ctx: &StatCtx, panel: usize) -> Frame {
    let xs = col(data, "x", rows);
    let w = weights(data, rows);
    let breaks = bin_breaks((ctx.x_range)(panel), ctx.params.bins, ctx.params.binwidth);
    let nb = breaks.len() - 1;
    let mut counts = vec![0.0; nb];
    for (k, &x) in xs.iter().enumerate() {
        if let Some(b) = bin_index(&breaks, x) {
            counts[b] += w.as_ref().map_or(1.0, |w| w[k]);
        }
    }
    let total: f64 = counts.iter().sum();
    let mut xmin: Vec<f64> = breaks[..nb].to_vec();
    let mut xmax: Vec<f64> = breaks[1..].to_vec();
    if ctx.geom == Geom::Freqpoly {
        // Pad with empty bins so the polygon returns to zero.
        let width = breaks[1] - breaks[0];
        xmin.insert(0, breaks[0] - width);
        xmax.insert(0, breaks[0]);
        xmin.push(breaks[nb]);
        xmax.push(breaks[nb] + width);
        counts.insert(0, 0.0);
        counts.push(0.0);
    }
    let n = counts.len();
    let width: Vec<f64> = (0..n).map(|i| xmax[i] - xmin[i]).collect();
    let density: Vec<f64> = (0..n).map(|i| if total > 0.0 { counts[i] / width[i] / total } else { 0.0 }).collect();
    let max_c = counts.iter().copied().fold(0.0, f64::max).max(f64::MIN_POSITIVE);
    let max_d = density.iter().copied().fold(0.0, f64::max).max(f64::MIN_POSITIVE);
    let mut f = Frame::new(n);
    f.set_num("x", (0..n).map(|i| (xmin[i] + xmax[i]) / 2.0).collect());
    f.set_num("y", if ctx.params.bin_y == BinY::Density { density.clone() } else { counts.clone() });
    f.set_num("ncount", counts.iter().map(|c| c / max_c).collect());
    f.set_num("ndensity", density.iter().map(|d| d / max_d).collect());
    f.set_num("count", counts);
    f.set_num("density", density);
    f.set_num("xmin", xmin);
    f.set_num("xmax", xmax);
    f.set_num("width", width);
    f
}

fn count(data: &Frame, rows: &[usize], ctx: &StatCtx) -> Frame {
    let xs = col(data, "x", rows);
    let w = weights(data, rows);
    let mut uniq: Vec<f64> = sorted(&xs);
    uniq.dedup();
    let mut counts = vec![0.0; uniq.len()];
    for (k, &x) in xs.iter().enumerate() {
        if let Ok(i) = uniq.binary_search_by(|u| u.total_cmp(&x)) {
            counts[i] += w.as_ref().map_or(1.0, |w| w[k]);
        }
    }
    let total: f64 = counts.iter().sum();
    let n = uniq.len();
    let width = ctx.params.width.unwrap_or(0.9) * ctx.x_res;
    let mut f = Frame::new(n);
    f.set_num("prop", counts.iter().map(|c| c / total).collect());
    f.set_num("y", counts.clone());
    f.set_num("count", counts);
    f.set_num("x", uniq);
    f.set_num("width", vec![width; n]);
    f
}

fn density(data: &Frame, rows: &[usize], ctx: &StatCtx, panel: usize) -> Frame {
    let xs = col(data, "x", rows);
    let w = weights(data, rows);
    let (lo, hi) = (ctx.x_range)(panel);
    let at = linspace(lo, hi, 512);
    if xs.len() < 2 {
        return Frame::new(0);
    }
    let bw = bw_nrd0(&xs) * ctx.params.adjust;
    let d = kde(&xs, w.as_deref(), bw, &at);
    let max = d.iter().copied().fold(0.0, f64::max).max(f64::MIN_POSITIVE);
    let n = at.len();
    let nx = xs.len() as f64;
    let mut f = Frame::new(n);
    f.set_num("count", d.iter().map(|v| v * nx).collect());
    f.set_num("scaled", d.iter().map(|v| v / max).collect());
    f.set_num("y", d.clone());
    f.set_num("density", d);
    f.set_num("x", at);
    f
}

fn boxplot(data: &Frame, rows: &[usize], ctx: &StatCtx) -> Frame {
    let ys = sorted(&col(data, "y", rows));
    if ys.is_empty() {
        return Frame::new(0);
    }
    let q1 = quantile_sorted(&ys, 0.25);
    let q2 = quantile_sorted(&ys, 0.5);
    let q3 = quantile_sorted(&ys, 0.75);
    let iqr = q3 - q1;
    let (lo_fence, hi_fence) = (q1 - ctx.params.coef * iqr, q3 + ctx.params.coef * iqr);
    let inside: Vec<f64> = ys.iter().copied().filter(|&y| y >= lo_fence && y <= hi_fence).collect();
    let outliers: Vec<f64> = ys.iter().copied().filter(|&y| y < lo_fence || y > hi_fence).collect();
    let x = data.num("x").map_or(0.0, |v| v[rows[0]]);
    let width = ctx.params.width.unwrap_or(0.9) * ctx.x_res;
    let mut f = Frame::new(1);
    f.set_num("x", vec![x]);
    f.set_num("ymin", vec![inside.first().copied().unwrap_or(q1)]);
    f.set_num("lower", vec![q1]);
    f.set_num("middle", vec![q2]);
    f.set_num("upper", vec![q3]);
    f.set_num("ymax", vec![inside.last().copied().unwrap_or(q3)]);
    f.set_num("width", vec![width]);
    f.set_num("n", vec![ys.len() as f64]);
    f.set("outliers", Vals::List(vec![outliers]));
    f
}

fn ydensity(data: &Frame, rows: &[usize], ctx: &StatCtx) -> Frame {
    let ys = col(data, "y", rows);
    let w = weights(data, rows);
    if ys.len() < 2 {
        return Frame::new(0);
    }
    let s = sorted(&ys);
    let bw = bw_nrd0(&ys) * ctx.params.adjust;
    let modifier = if ctx.params.trim { 0.0 } else { 3.0 };
    let at = linspace(s[0] - modifier * bw, s[s.len() - 1] + modifier * bw, 512);
    let d = kde(&ys, w.as_deref(), bw, &at);
    let x = data.num("x").map_or(0.0, |v| v[rows[0]]);
    let n = at.len();
    let mut f = Frame::new(n);
    f.set_num("x", vec![x; n]);
    f.set_num("density", d);
    f.set_num("y", at);
    f.set_num("width", vec![ctx.params.width.unwrap_or(0.9) * ctx.x_res; n]);
    f
}

/// Violin half-widths: density relative to the largest density in the panel (scale = "area").
fn violin_widths(f: &mut Frame) {
    let Some(d) = f.num("density").map(<[f64]>::to_vec) else { return };
    let mut vw = vec![0.0; f.n];
    for (_, rows) in f.split_panels() {
        let max = rows.iter().map(|&i| d[i]).fold(0.0, f64::max).max(f64::MIN_POSITIVE);
        for i in rows {
            vw[i] = d[i] / max;
        }
    }
    f.set_num("violinwidth", vw);
}

/// Counts of identical (x, y) points, for geom_count.
fn sum(data: &Frame, rows: &[usize], panel: usize) -> Frame {
    use std::collections::BTreeMap;
    let (Some(x), Some(y)) = (data.num("x"), data.num("y")) else { return Frame::new(0) };
    let mut first: BTreeMap<(usize, u64, u64), usize> = BTreeMap::new();
    let mut n: BTreeMap<(usize, u64, u64), f64> = BTreeMap::new();
    let mut group_total: BTreeMap<usize, f64> = BTreeMap::new();
    for &i in rows {
        let k = (data.group[i], x[i].to_bits(), y[i].to_bits());
        first.entry(k).or_insert(i);
        *n.entry(k).or_default() += 1.0;
        *group_total.entry(data.group[i]).or_default() += 1.0;
    }
    let idx: Vec<usize> = first.values().copied().collect();
    let mut f = data.take(&idx);
    f.set_num("prop", first.keys().map(|k| n[k] / group_total[&k.0]).collect());
    f.set_num("n", first.keys().map(|k| n[k]).collect());
    f.panel = vec![panel; f.n];
    f
}

/// Interpolate each group onto the union of x values in the panel, so areas stack cleanly.
fn align(data: &Frame, rows: &[usize]) -> Frame {
    let (Some(x), Some(y)) = (data.num("x"), data.num("y")) else { return data.take(rows) };
    let mut ux: Vec<f64> = sorted(&rows.iter().map(|&i| x[i]).collect::<Vec<_>>());
    ux.dedup();
    let mut out = Frame::new(0);
    let mut groups: Vec<usize> = rows.iter().map(|&i| data.group[i]).collect();
    groups.sort_unstable();
    groups.dedup();
    for g in groups {
        let mut gr: Vec<usize> = rows.iter().copied().filter(|&i| data.group[i] == g).collect();
        gr.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
        let (gx, gy): (Vec<f64>, Vec<f64>) = gr.iter().map(|&i| (x[i], y[i])).unzip();
        let (lo, hi) = (gx[0], gx[gx.len() - 1]);
        let xs: Vec<f64> = ux.iter().copied().filter(|&v| v >= lo && v <= hi).collect();
        let ys: Vec<f64> = xs
            .iter()
            .map(|&v| {
                let k = gx.partition_point(|&a| a < v);
                if k < gx.len() && gx[k] == v {
                    gy[k]
                } else {
                    let (x0, x1, y0, y1) = (gx[k - 1], gx[k], gy[k - 1], gy[k]);
                    y0 + (y1 - y0) * (v - x0) / (x1 - x0)
                }
            })
            .collect();
        let mut f = Frame::new(xs.len());
        f.set_num("x", xs);
        f.set_num("y", ys);
        f.group = vec![g; f.n];
        f.panel = vec![data.panel[gr[0]]; f.n];
        f.carry_constants(data, &gr, &["x", "y"]);
        out.append(f);
    }
    out
}

fn bin2d(data: &Frame, rows: &[usize], ctx: &StatCtx, panel: usize) -> Frame {
    let xs = col(data, "x", rows);
    let ys = col(data, "y", rows);
    let w = weights(data, rows);
    let edges = |(lo, hi): (f64, f64)| {
        let bins = ctx.params.bins.max(1);
        let width = ctx.params.binwidth.unwrap_or((hi - lo).max(1e-9) / bins as f64);
        let n = (((hi - lo) / width).ceil() as usize).max(1);
        (0..=n).map(|i| lo + i as f64 * width).collect::<Vec<f64>>()
    };
    let (bx, by) = (edges((ctx.x_range)(panel)), edges((ctx.y_range)(panel)));
    let mut counts = std::collections::BTreeMap::new();
    for k in 0..xs.len() {
        let (Some(i), Some(j)) = (bin_index(&bx, xs[k]), bin_index(&by, ys[k])) else { continue };
        *counts.entry((i, j)).or_insert(0.0) += w.as_ref().map_or(1.0, |w| w[k]);
    }
    let total: f64 = counts.values().sum();
    let n = counts.len();
    let mut f = Frame::new(n);
    let cells: Vec<((usize, usize), f64)> = counts.into_iter().collect();
    f.set_num("xmin", cells.iter().map(|((i, _), _)| bx[*i]).collect());
    f.set_num("xmax", cells.iter().map(|((i, _), _)| bx[*i + 1]).collect());
    f.set_num("ymin", cells.iter().map(|((_, j), _)| by[*j]).collect());
    f.set_num("ymax", cells.iter().map(|((_, j), _)| by[*j + 1]).collect());
    f.set_num("x", cells.iter().map(|((i, _), _)| (bx[*i] + bx[*i + 1]) / 2.0).collect());
    f.set_num("y", cells.iter().map(|((_, j), _)| (by[*j] + by[*j + 1]) / 2.0).collect());
    f.set_num("density", cells.iter().map(|(_, c)| c / total).collect());
    f.set_num("count", cells.iter().map(|(_, c)| *c).collect());
    f
}

/// mean ± standard error of y at each x.
fn summary(data: &Frame, rows: &[usize]) -> Frame {
    let xs = col(data, "x", rows);
    let ys = col(data, "y", rows);
    let mut ux = sorted(&xs);
    ux.dedup();
    let mut out = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for &u in &ux {
        let v: Vec<f64> = xs.iter().zip(&ys).filter(|(x, _)| **x == u).map(|(_, y)| *y).collect();
        let m = mean(&v);
        let se = sd(&v) / (v.len() as f64).sqrt();
        out.0.push(u);
        out.1.push(m);
        out.2.push(m - se);
        out.3.push(m + se);
    }
    let mut f = Frame::new(ux.len());
    f.set_num("x", out.0);
    f.set_num("y", out.1);
    f.set_num("ymin", out.2);
    f.set_num("ymax", out.3);
    f
}

fn ecdf(data: &Frame, rows: &[usize]) -> Frame {
    let xs = sorted(&col(data, "x", rows));
    let n = xs.len() as f64;
    let mut ux = xs.clone();
    ux.dedup();
    let mut x = vec![f64::NEG_INFINITY];
    let mut y = vec![0.0];
    for &u in &ux {
        x.push(u);
        y.push(xs.partition_point(|&v| v <= u) as f64 / n);
    }
    x.push(f64::INFINITY);
    y.push(1.0);
    let mut f = Frame::new(x.len());
    f.set_num("x", x);
    f.set_num("y", y);
    f
}

/// Sample quantiles against normal theoretical quantiles (`ppoints`).
fn qq(data: &Frame, rows: &[usize]) -> Frame {
    let ys = sorted(&col(data, "y", rows));
    let n = ys.len();
    let a = if n <= 10 { 3.0 / 8.0 } else { 0.5 };
    let x: Vec<f64> = (1..=n).map(|i| qnorm((i as f64 - a) / (n as f64 + 1.0 - 2.0 * a))).collect();
    let mut f = Frame::new(n);
    f.set_num("x", x);
    f.set_num("y", ys);
    f
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ggplot_bin_breaks() {
        // ggplot2: range 0..10 with bins = 5 -> width 2.5, breaks -1.25, 1.25, ..., 11.25
        let b = bin_breaks((0.0, 10.0), 5, None);
        assert_eq!(b.len(), 6);
        assert!((b[0] + 1.25).abs() < 1e-9 && (b[5] - 11.25).abs() < 1e-9, "{b:?}");
        assert_eq!(bin_index(&b, 0.0), Some(0));
        assert_eq!(bin_index(&b, 1.25), Some(0)); // right-closed
        assert_eq!(bin_index(&b, 10.0), Some(4));
    }
}
