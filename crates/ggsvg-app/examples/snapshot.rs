//! Dev tool: render a CSV with the default spec and write SVG + PNG, to eyeball output without the GUI.
//! Usage: cargo run -p ggsvg-app --example snapshot -- data.csv out_stem [x y]   (env: TITLE, COLOR, SIZE, ALPHA, GEOM, THEME)

use ggsvg_core::{DataFrame, PlotSpec};
use resvg::{tiny_skia, usvg};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let df = DataFrame::from_csv_path(&args[0]).expect("read csv");
    let mut spec = PlotSpec::default();
    let numeric: Vec<String> = df.numeric_column_names().map(str::to_owned).collect();
    spec.aes.x = args.get(2).cloned().or_else(|| numeric.first().cloned());
    spec.aes.y = args.get(3).cloned().or_else(|| numeric.get(1).cloned());
    spec.title = std::env::var("TITLE").unwrap_or_default();
    spec.aes.color = std::env::var("COLOR").ok();
    spec.aes.size = std::env::var("SIZE").ok();
    spec.aes.alpha = std::env::var("ALPHA").ok();
    if let Ok(t) = std::env::var("THEME") {
        spec.theme = ggsvg_core::Theme::presets().into_iter().find(|x| x.name.eq_ignore_ascii_case(&t)).expect("theme");
    }
    if let Ok(g) = std::env::var("GEOM") {
        spec.geom = ggsvg_core::Geom::ALL.into_iter().find(|x| x.name().eq_ignore_ascii_case(&g)).expect("geom");
    }
    let svg = ggsvg_core::render(&spec, &df).expect("render");
    std::fs::write(format!("{}.svg", args[1]), &svg).unwrap();

    let fonts = usvg::FontdbResolver::system();
    let resolvers = usvg::Resolvers { font: &fonts, ..usvg::Resolvers::default() };
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &resolvers).unwrap();
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width() * 2, size.height() * 2).unwrap();
    resvg::render(&tree, tiny_skia::Transform::from_scale(2.0, 2.0), &mut pixmap.as_mut());
    pixmap.save_png(format!("{}.png", args[1])).unwrap();
}
