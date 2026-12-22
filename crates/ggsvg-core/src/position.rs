//! Position adjustments (ggplot's `position_*`), applied per facet panel after the stat.

use std::collections::BTreeMap;

use crate::frame::Frame;
use crate::spec::{Geom, Params, Position};
use crate::stat::math::Rng;

fn key(v: f64) -> u64 {
    // Round so bars from different groups at "the same" x match despite float noise.
    ((v * 1e9).round() as i64) as u64
}

pub fn adjust(position: Position, geom: Geom, f: &mut Frame, params: &Params, x_res: f64, y_res: f64) {
    match position {
        Position::Identity => {}
        Position::Stack => stack(f, false),
        Position::Fill => stack(f, true),
        Position::Dodge => dodge(f, geom, params, x_res),
        Position::Jitter => jitter(f, params, x_res, y_res),
        Position::Nudge => nudge(f, params),
    }
}

/// Stacks y within each x so that the first group ends up on top (ggplot's default order).
fn stack(f: &mut Frame, normalise: bool) {
    let Some(y) = f.num("y").map(<[f64]>::to_vec) else { return };
    let xs: Vec<f64> = f.num("xmin").or(f.num("x")).map(<[f64]>::to_vec).unwrap_or_else(|| vec![0.0; f.n]);
    let mut slots: BTreeMap<(usize, u64), Vec<usize>> = BTreeMap::new();
    for i in 0..f.n {
        if y[i].is_finite() {
            slots.entry((f.panel[i], key(xs[i]))).or_default().push(i);
        }
    }
    let (mut ymin, mut ymax) = (vec![f64::NAN; f.n], vec![f64::NAN; f.n]);
    for rows in slots.values_mut() {
        rows.sort_by(|&a, &b| f.group[b].cmp(&f.group[a]).then(b.cmp(&a)));
        let total: f64 = rows.iter().map(|&i| y[i].abs()).sum();
        let scale = if normalise && total > 0.0 { 1.0 / total } else { 1.0 };
        let (mut pos, mut neg) = (0.0, 0.0);
        for &i in rows.iter() {
            let v = y[i] * scale;
            if v >= 0.0 {
                ymin[i] = pos;
                pos += v;
                ymax[i] = pos;
            } else {
                ymax[i] = neg;
                neg += v;
                ymin[i] = neg;
            }
        }
    }
    let top: Vec<f64> = (0..f.n).map(|i| if y[i] >= 0.0 { ymax[i] } else { ymin[i] }).collect();
    f.set_num("ymin", ymin);
    f.set_num("ymax", ymax);
    f.set_num("y", top);
}

/// Places groups side by side within each x; the width is shared among the most groups at any x.
fn dodge(f: &mut Frame, geom: Geom, params: &Params, x_res: f64) {
    let Some(x) = f.num("x").map(<[f64]>::to_vec) else { return };
    let default_w = params.width.unwrap_or(0.9) * x_res;
    let widths: Vec<f64> = match (f.num("xmin"), f.num("xmax"), f.num("width")) {
        (Some(a), Some(b), _) => a.iter().zip(b).map(|(a, b)| b - a).collect(),
        (_, _, Some(w)) => w.to_vec(),
        _ => vec![params.dodge_width.unwrap_or(default_w); f.n],
    };
    let mut slots: BTreeMap<(usize, u64), Vec<usize>> = BTreeMap::new();
    for i in 0..f.n {
        slots.entry((f.panel[i], key(x[i]))).or_default().push(i);
    }
    let mut n_per_panel: BTreeMap<usize, usize> = BTreeMap::new();
    for ((p, _), rows) in &slots {
        let mut g: Vec<usize> = rows.iter().map(|&i| f.group[i]).collect();
        g.sort_unstable();
        g.dedup();
        let e = n_per_panel.entry(*p).or_default();
        *e = (*e).max(g.len());
    }
    let pad = if matches!(geom, Geom::Boxplot | Geom::Violin) { 0.1 } else { 0.0 };
    let (mut nx, mut nmin, mut nmax, mut nw) = (x.clone(), vec![f64::NAN; f.n], vec![f64::NAN; f.n], widths.clone());
    for ((p, _), rows) in &slots {
        let n = n_per_panel[p].max(1) as f64;
        let mut groups: Vec<usize> = rows.iter().map(|&i| f.group[i]).collect();
        groups.sort_unstable();
        groups.dedup();
        for &i in rows {
            let w = params.dodge_width.unwrap_or(widths[i]);
            let rank = groups.iter().position(|&g| g == f.group[i]).unwrap() as f64;
            let slot = w / n;
            let lo = x[i] - w / 2.0 + rank * slot;
            let inner = slot * (1.0 - pad);
            nmin[i] = lo + (slot - inner) / 2.0;
            nmax[i] = nmin[i] + inner;
            nx[i] = lo + slot / 2.0;
            nw[i] = inner;
        }
    }
    // Rows that share x but differ only in y (e.g. a violin's outline) keep a common offset.
    f.set_num("x", nx);
    if f.has("xmin") || matches!(geom, Geom::Bar | Geom::Col | Geom::Histogram | Geom::Boxplot | Geom::Crossbar | Geom::ErrorBar | Geom::Tile) {
        f.set_num("xmin", nmin);
        f.set_num("xmax", nmax);
    }
    if f.has("width") {
        f.set_num("width", nw);
    }
}

fn jitter(f: &mut Frame, params: &Params, x_res: f64, y_res: f64) {
    let mut rng = Rng::new(0x5eed_1234);
    let (w, h) = (params.jitter_width.unwrap_or(0.4 * x_res), params.jitter_height.unwrap_or(0.4 * y_res));
    if let Some(x) = f.num_mut("x") {
        for v in x.iter_mut() {
            *v += (rng.uniform() * 2.0 - 1.0) * w;
        }
    }
    if let Some(y) = f.num_mut("y") {
        for v in y.iter_mut() {
            *v += (rng.uniform() * 2.0 - 1.0) * h;
        }
    }
}

fn nudge(f: &mut Frame, params: &Params) {
    for (name, d) in [("x", params.nudge_x), ("y", params.nudge_y)] {
        if let Some(v) = f.num_mut(name) {
            v.iter_mut().for_each(|a| *a += d);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stacks_first_group_on_top() {
        let mut f = Frame::new(2);
        f.set_num("x", vec![1.0, 1.0]);
        f.set_num("y", vec![2.0, 3.0]);
        f.group = vec![0, 1];
        stack(&mut f, false);
        assert_eq!(f.num("ymin").unwrap(), [3.0, 0.0]);
        assert_eq!(f.num("ymax").unwrap(), [5.0, 3.0]);
    }
}
