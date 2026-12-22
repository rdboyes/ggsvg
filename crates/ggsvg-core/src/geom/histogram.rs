use crate::mapping::{ColorScale, Resolved};
use crate::render::Ctx;
use crate::scale;
use crate::svg::{esc, n};

/// Binned counts, `counts[group][bin]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Hist {
    pub edges: Vec<f64>,
    pub counts: Vec<Vec<usize>>,
}

impl Hist {
    pub fn compute(xs: &[f64], groups: &[usize], n_groups: usize, bins: usize) -> Self {
        let bins = bins.max(1);
        let (lo, hi) = scale::extent(xs.iter().copied()).unwrap_or((0.0, 1.0));
        let w = (hi - lo) / bins as f64;
        let edges = (0..=bins).map(|i| lo + i as f64 * w).collect();
        let mut counts = vec![vec![0; bins]; n_groups.max(1)];
        for (&x, &g) in xs.iter().zip(groups) {
            let b = (((x - lo) / w) as usize).min(bins - 1); // max value falls in the last bin
            counts[g][b] += 1;
        }
        Self { edges, counts }
    }

    pub fn max_total(&self) -> usize {
        (0..self.edges.len() - 1).map(|b| self.counts.iter().map(|c| c[b]).sum()).max().unwrap_or(0)
    }

    pub fn x_extent(&self) -> (f64, f64) {
        (self.edges[0], *self.edges.last().unwrap())
    }
}

pub fn draw(ctx: &mut Ctx, r: &Resolved, h: &Hist, alpha: f64) {
    let colors: Vec<String> = match &r.color {
        ColorScale::Categorical { colors, .. } => colors.clone(),
        ColorScale::Constant(c) => vec![c.clone()],
        ColorScale::Continuous { .. } => unreachable!("rejected in mapping::resolve"),
    };
    let sep = format!(r#"stroke="{}" stroke-width="0.75""#, esc(&ctx.theme.panel_background));
    ctx.svg.open(r#"g class="geom-histogram""#);
    for b in 0..h.edges.len() - 1 {
        let (x0, x1) = (ctx.x.map(h.edges[b]), ctx.x.map(h.edges[b + 1]));
        let mut base = 0usize;
        for (g, counts) in h.counts.iter().enumerate() {
            let c = counts[b];
            if c == 0 {
                continue;
            }
            let (y0, y1) = (ctx.y.map(base as f64), ctx.y.map((base + c) as f64));
            let attrs = format!(r#"fill="{}" fill-opacity="{}" {sep}"#, esc(&colors[g]), n(alpha));
            ctx.svg.rect(x0, y1, x1 - x0, y0 - y1, &attrs);
            base += c;
        }
    }
    ctx.svg.close("g");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bins_and_stacks() {
        let h = Hist::compute(&[0.0, 1.0, 2.0, 3.0, 4.0], &[0, 0, 1, 1, 1], 2, 2);
        assert_eq!(h.edges, [0.0, 2.0, 4.0]);
        assert_eq!(h.counts, [vec![2, 0], vec![0, 3]]);
        assert_eq!(h.max_total(), 3);
    }
}
