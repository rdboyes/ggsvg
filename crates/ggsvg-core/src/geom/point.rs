use crate::render::Ctx;
use crate::svg::esc;

pub fn draw(ctx: &mut Ctx, xs: &[f64], ys: &[f64]) {
    let attrs = format!(r#"fill="{}" fill-opacity="0.8""#, esc(&ctx.theme.mark));
    ctx.svg.open(r#"g class="geom-point""#);
    for (&x, &y) in xs.iter().zip(ys) {
        let (px, py) = (ctx.x.map(x), ctx.y.map(y));
        ctx.svg.circle(px, py, 3.5, &attrs);
    }
    ctx.svg.close("g");
}
