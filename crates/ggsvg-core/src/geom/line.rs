use crate::mapping::{ColorScale, Resolved};
use crate::render::Ctx;
use crate::svg::{esc, n};

/// One polyline per group, sorted by x. A numeric color column colors each segment by its start point.
pub fn draw(ctx: &mut Ctx, r: &Resolved, width: f64, alpha: f64) {
    let rows = &r.rows;
    let groups = match &r.color {
        ColorScale::Categorical { levels, .. } => levels.len(),
        _ => 1,
    };
    let stroke = |c: &str| {
        format!(
            r#"stroke="{}" stroke-width="{}" stroke-opacity="{}" stroke-linejoin="round" stroke-linecap="round""#,
            esc(c),
            n(width),
            n(alpha)
        )
    };
    ctx.svg.open(r#"g class="geom-line""#);
    for g in 0..groups {
        let mut idx: Vec<usize> = (0..rows.x.len()).filter(|&i| rows.group[i] == g).collect();
        idx.sort_by(|&a, &b| rows.x[a].total_cmp(&rows.x[b]));
        let pts: Vec<(f64, f64)> = idx.iter().map(|&i| (ctx.x.map(rows.x[i]), ctx.y.map(rows.y[i]))).collect();
        match &r.color {
            ColorScale::Continuous { .. } => {
                for (w, seg) in idx.windows(2).zip(pts.windows(2)) {
                    ctx.svg.polyline(seg, &stroke(&rows.color[w[0]]));
                }
            }
            _ => {
                if let Some(&first) = idx.first() {
                    ctx.svg.polyline(&pts, &stroke(&rows.color[first]));
                }
            }
        }
    }
    ctx.svg.close("g");
}
