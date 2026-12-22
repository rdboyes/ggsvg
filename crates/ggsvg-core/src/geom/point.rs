use crate::mapping::Rows;
use crate::render::Ctx;
use crate::svg::{esc, n};

pub fn draw(ctx: &mut Ctx, rows: &Rows) {
    ctx.svg.open(r#"g class="geom-point""#);
    for i in 0..rows.x.len() {
        let (px, py) = (ctx.x.map(rows.x[i]), ctx.y.map(rows.y[i]));
        let attrs = format!(r#"fill="{}" fill-opacity="{}""#, esc(&rows.color[i]), n(rows.alpha[i]));
        ctx.svg.circle(px, py, rows.size[i], &attrs);
    }
    ctx.svg.close("g");
}
