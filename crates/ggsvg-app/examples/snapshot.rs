//! Dev tool: render a CSV and write SVG + PNG, to eyeball output without the GUI.
//!
//! Usage: cargo run -p ggsvg-app --example snapshot -- data.csv out_stem
//! Env:
//!   MAP="x=col,y=col,color=col,..."   plot-level mapping
//!   GEOM="Point,Smooth"               layers (geom names, case-insensitive)
//!   POSITION="dodge"                  position for every layer
//!   FACET="wrap:col" | "grid:rows~cols" (+ ":free")
//!   COORD="flip" | "polar" | "polar-y" | "fixed"
//!   XTRANS / YTRANS = log10 | sqrt | reverse
//!   PALETTE="viridis" | "brewer:Set1" | "hue"   (color and fill)
//!   LEGEND = right | left | top | bottom | none
//!   THEME, TITLE, SUBTITLE, CAPTION

use ggsvg_core::{
    Aes, Channel, Coord, DataFrame, Facet, FacetScales, Geom, Layer, LegendPosition, Palette, PlotSpec, Position, Theta, Transform,
};
use resvg::{tiny_skia, usvg};

fn env(k: &str) -> Option<String> {
    std::env::var(k).ok().filter(|v| !v.is_empty())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let df = DataFrame::from_csv_path(&args[0]).expect("read csv");
    let mut spec = PlotSpec { aes: Aes::new(), ..PlotSpec::default() };
    for pair in env("MAP").unwrap_or_default().split(',').filter(|s| !s.is_empty()) {
        let (k, v) = pair.split_once('=').expect("MAP entries look like x=col");
        let ch = Channel::ALL.into_iter().find(|c| c.name() == k).expect("channel");
        spec.aes.set(ch, v);
    }
    if let Some(g) = env("GEOM") {
        spec.layers = g
            .split(',')
            .map(|name| Layer::new(Geom::ALL.into_iter().find(|x| x.name().eq_ignore_ascii_case(name.trim())).expect("geom")))
            .collect();
    }
    if let Some(p) = env("POSITION") {
        let p = Position::ALL.into_iter().find(|x| x.name().eq_ignore_ascii_case(&p)).expect("position");
        spec.layers.iter_mut().for_each(|l| l.position = p);
    }
    if let Some(f) = env("FACET") {
        let parts: Vec<&str> = f.split(':').collect();
        let scales = if parts.get(2) == Some(&"free") { FacetScales::Free } else { FacetScales::Fixed };
        spec.facet = match parts[0] {
            "wrap" => Facet::Wrap { column: parts[1].into(), ncol: None, scales },
            _ => {
                let (r, c) = parts[1].split_once('~').unwrap();
                let opt = |s: &str| (!s.is_empty()).then(|| s.to_string());
                Facet::Grid { rows: opt(r), cols: opt(c), scales }
            }
        };
    }
    spec.coord = match env("COORD").as_deref() {
        Some("flip") => Coord::Cartesian { flip: true, ratio: None, xlim: (None, None), ylim: (None, None) },
        Some("fixed") => Coord::Cartesian { flip: false, ratio: Some(1.0), xlim: (None, None), ylim: (None, None) },
        Some("polar") => Coord::Polar { theta: Theta::X },
        Some("polar-y") => Coord::Polar { theta: Theta::Y },
        _ => Coord::default(),
    };
    let trans = |k: &str| env(k).map(|t| Transform::ALL.into_iter().find(|x| x.name() == t).expect("transform"));
    if let Some(t) = trans("XTRANS") {
        spec.scales.x.transform = t;
    }
    if let Some(t) = trans("YTRANS") {
        spec.scales.y.transform = t;
    }
    if let Some(p) = env("PALETTE") {
        let pal = match p.split_once(':') {
            Some(("brewer", n)) => Palette::Brewer(ggsvg_core::palette::BREWER.iter().find(|b| b.0 == n).expect("brewer").0),
            _ if p == "hue" => Palette::Hue,
            _ => Palette::Viridis(ggsvg_core::palette::VIRIDIS_OPTIONS.iter().find(|o| **o == p).expect("viridis option")),
        };
        spec.scales.color = pal.clone();
        spec.scales.fill = pal;
    }
    if let Some(t) = env("THEME") {
        spec.theme = ggsvg_core::Theme::presets().into_iter().find(|x| x.name.eq_ignore_ascii_case(&t)).expect("theme");
    }
    if let Some(l) = env("LEGEND") {
        spec.theme.legend = LegendPosition::ALL.into_iter().find(|x| x.name() == l).expect("legend position");
    }
    spec.labels.title = env("TITLE").unwrap_or_default();
    spec.labels.subtitle = env("SUBTITLE").unwrap_or_default();
    spec.labels.caption = env("CAPTION").unwrap_or_default();

    let svg = match ggsvg_core::render(&spec, &df) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("render error: {e}");
            std::process::exit(1);
        }
    };
    std::fs::write(format!("{}.svg", args[1]), &svg).unwrap();

    let fonts = usvg::FontdbResolver::system();
    let resolvers = usvg::Resolvers { font: &fonts, ..usvg::Resolvers::default() };
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &resolvers).unwrap();
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width() * 2, size.height() * 2).unwrap();
    resvg::render(&tree, tiny_skia::Transform::from_scale(2.0, 2.0), &mut pixmap.as_mut());
    pixmap.save_png(format!("{}.png", args[1])).unwrap();
}
