use ggsvg_core::{
    Aes, Channel, Coord, DataFrame, Element, Facet, FacetScales, Geom, Layer, LayerMapping, LegendPosition, Palette, PlotSpec,
    Position, Theme, Theta, Transform, render, render_with_layout,
};

fn data(name: &str) -> DataFrame {
    let path = format!("{}/../../examples/data/{name}", env!("CARGO_MANIFEST_DIR"));
    DataFrame::from_csv_path(path).unwrap()
}

fn aes(pairs: &[(Channel, &str)]) -> Aes {
    pairs.iter().fold(Aes::new(), |a, (c, v)| a.with(*c, *v))
}

use Channel::*;

fn penguins(geom: Geom, pairs: &[(Channel, &str)]) -> PlotSpec {
    PlotSpec::new(geom, aes(pairs))
}

/// Renders, checks the output parses as SVG, and snapshots it.
fn check(name: &str, spec: &PlotSpec, df: &DataFrame) {
    let svg = render(spec, df).unwrap_or_else(|e| panic!("{name}: {e}"));
    usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).expect("valid SVG");
    insta::assert_snapshot!(name, svg);
}

#[test]
fn scatter_two_columns() {
    let mut spec = penguins(Geom::Point, &[(X, "height_cm"), (Y, "weight_kg")]);
    spec.labels.title = "Height vs weight".into();
    check("scatter_two_columns", &spec, &data("two_col.csv"));
}

#[test]
fn missing_mapping_is_an_error() {
    assert!(render(&PlotSpec::default(), &data("two_col.csv")).is_err());
}

#[test]
fn scatter_chosen_columns_of_three() {
    let mut spec = penguins(Geom::Point, &[(X, "time_s"), (Y, "pressure_kpa")]);
    spec.labels.x = Some("Time (s)".into());
    check("scatter_chosen_columns_of_three", &spec, &data("three_col.csv"));
}

#[test]
fn categorical_color() {
    let spec = penguins(Geom::Point, &[(X, "bill_length_mm"), (Y, "bill_depth_mm"), (Color, "species")]);
    check("categorical_color", &spec, &data("mixed.csv"));
}

#[test]
fn continuous_color_size_alpha() {
    let spec = penguins(
        Geom::Point,
        &[(X, "bill_length_mm"), (Y, "bill_depth_mm"), (Color, "body_mass_g"), (Size, "body_mass_g"), (Alpha, "bill_depth_mm")],
    );
    check("continuous_color_size_alpha", &spec, &data("mixed.csv"));
}

#[test]
fn text_column_on_size_is_an_error() {
    let spec = penguins(Geom::Point, &[(X, "bill_length_mm"), (Y, "bill_depth_mm"), (Size, "species")]);
    assert!(render(&spec, &data("mixed.csv")).is_err());
}

#[test]
fn text_column_on_a_continuous_stat_is_an_error() {
    let spec = penguins(Geom::Histogram, &[(X, "species")]);
    assert!(render(&spec, &data("mixed.csv")).is_err());
}

#[test]
fn line_grouped_by_color() {
    let spec = penguins(Geom::Line, &[(X, "week"), (Y, "sales"), (Color, "region")]);
    check("line_grouped_by_color", &spec, &data("series.csv"));
}

#[test]
fn histogram_stacked() {
    let spec = penguins(Geom::Histogram, &[(X, "body_mass_g"), (Fill, "species")]);
    check("histogram_stacked", &spec, &data("mixed.csv"));
}

#[test]
fn histogram_ignores_y() {
    let spec = penguins(Geom::Histogram, &[(X, "body_mass_g"), (Y, "species")]);
    assert!(render(&spec, &data("mixed.csv")).is_ok(), "y is not used by histograms");
}

#[test]
fn every_theme_preset() {
    for theme in Theme::presets() {
        let name = theme.name.to_lowercase();
        let mut spec = penguins(Geom::Point, &[(X, "bill_length_mm"), (Y, "bill_depth_mm"), (Color, "species")]);
        spec.labels.title = format!("{} theme", theme.name);
        spec.theme = theme;
        check(&format!("theme_{name}"), &spec, &data("mixed.csv"));
    }
}

#[test]
fn top_legend_with_gradient_and_size() {
    for theme in [Theme::news(), Theme::finance()] {
        let name = format!("top_legend_{}", theme.name.to_lowercase());
        let mut spec =
            penguins(Geom::Point, &[(X, "bill_length_mm"), (Y, "bill_depth_mm"), (Color, "body_mass_g"), (Size, "bill_depth_mm")]);
        spec.labels.title = "Bill shape".into();
        spec.theme = theme;
        check(&name, &spec, &data("mixed.csv"));
    }
}

/// One snapshot per geom, with a typical mapping.
#[test]
fn geom_gallery() {
    let m = data("mixed.csv");
    let s = data("series.csv");
    let xy = [(X, "bill_length_mm"), (Y, "bill_depth_mm")];
    let cases: Vec<(&str, PlotSpec, &DataFrame)> = vec![
        ("jitter", penguins(Geom::Jitter, &[(X, "species"), (Y, "body_mass_g"), (Color, "species")]), &m),
        ("count", penguins(Geom::Count, &[(X, "species"), (Y, "species")]), &m),
        ("path", penguins(Geom::Path, &xy), &m),
        ("step", penguins(Geom::Step, &[(X, "week"), (Y, "sales"), (Color, "region")]), &s),
        ("area", penguins(Geom::Area, &[(X, "week"), (Y, "sales"), (Fill, "region")]), &s),
        ("bar", penguins(Geom::Bar, &[(X, "species"), (Fill, "species")]), &m),
        ("col", penguins(Geom::Col, &[(X, "region"), (Y, "sales")]), &s),
        ("freqpoly", penguins(Geom::Freqpoly, &[(X, "body_mass_g"), (Color, "species")]), &m),
        ("density", penguins(Geom::Density, &[(X, "body_mass_g"), (Fill, "species")]), &m),
        ("boxplot", penguins(Geom::Boxplot, &[(X, "species"), (Y, "body_mass_g")]), &m),
        ("violin", penguins(Geom::Violin, &[(X, "species"), (Y, "body_mass_g"), (Fill, "species")]), &m),
        ("smooth", penguins(Geom::Smooth, &xy), &m),
        ("text", penguins(Geom::Text, &[(X, "week"), (Y, "sales"), (Label, "region")]), &s),
        ("label", penguins(Geom::Label, &[(X, "week"), (Y, "sales"), (Label, "week")]), &s),
        ("tile", penguins(Geom::Tile, &[(X, "week"), (Y, "region"), (Fill, "sales")]), &s),
        ("bin2d", penguins(Geom::Bin2d, &xy), &m),
        ("segment", penguins(Geom::Segment, &[(X, "week"), (Y, "sales"), (Xend, "week"), (Yend, "sales")]), &s),
        ("rug", penguins(Geom::Rug, &xy), &m),
        ("qq", penguins(Geom::Qq, &[(Y, "body_mass_g")]), &m),
        ("ecdf", penguins(Geom::Ecdf, &[(X, "body_mass_g"), (Color, "species")]), &m),
        ("errorbar", penguins(Geom::ErrorBar, &[(X, "week"), (Ymin, "sales"), (Ymax, "sales")]), &s),
        ("pointrange", penguins(Geom::PointRange, &[(X, "bill_length_mm"), (Y, "bill_depth_mm"), (Ymin, "bill_depth_mm"), (Ymax, "body_mass_g")]), &m),
        ("rect", penguins(Geom::Rect, &[(Xmin, "week"), (Xmax, "sales"), (Ymin, "week"), (Ymax, "sales")]), &s),
    ];
    for (name, spec, df) in cases {
        check(&format!("geom_{name}"), &spec, df);
    }
}

#[test]
fn layers_reference_lines_and_overrides() {
    let m = data("mixed.csv");
    let mut spec = penguins(Geom::Point, &[(X, "bill_length_mm"), (Y, "bill_depth_mm"), (Color, "species")]);
    // The smooth ignores the plot's color mapping, so it fits all points at once.
    let mut smooth = Layer::new(Geom::Smooth);
    *smooth.aes.get_mut(Color) = LayerMapping::Unmapped;
    smooth.params.method = Some(ggsvg_core::spec::SmoothMethod::Lm);
    let mut h = Layer::new(Geom::HLine);
    h.params.yintercept = 17.0;
    let mut v = Layer::new(Geom::VLine);
    v.params.xintercept = 45.0;
    v.params.linetype = Some(ggsvg_core::Linetype::Dashed);
    spec.layers.extend([smooth, h, v, Layer::new(Geom::ABLine)]);
    check("layers_reference_lines", &spec, &m);
}

#[test]
fn positions() {
    let m = data("mixed.csv");
    for (name, pos) in [("dodge", Position::Dodge), ("fill", Position::Fill)] {
        let mut spec = penguins(Geom::Histogram, &[(X, "body_mass_g"), (Fill, "species")]);
        spec.layers[0].position = pos;
        spec.layers[0].params.bins = 10;
        check(&format!("position_{name}"), &spec, &m);
    }
}

#[test]
fn facets() {
    let m = data("mixed.csv");
    let xy = [(X, "bill_length_mm"), (Y, "body_mass_g")];
    let mut wrap = penguins(Geom::Point, &xy);
    wrap.facet = Facet::Wrap { column: "species".into(), ncol: Some(2), scales: FacetScales::Fixed };
    check("facet_wrap", &wrap, &m);
    let mut free = wrap.clone();
    free.facet = Facet::Wrap { column: "species".into(), ncol: None, scales: FacetScales::Free };
    check("facet_wrap_free", &free, &m);
    let s = data("series.csv");
    let mut grid = penguins(Geom::Line, &[(X, "week"), (Y, "sales")]);
    grid.facet = Facet::Grid { rows: Some("region".into()), cols: None, scales: FacetScales::FreeY };
    check("facet_grid_rows", &grid, &s);
    let (_, layout) = render_with_layout(&wrap, &m).unwrap();
    assert_eq!(layout.rects(Element::Panel).count(), 3);
    assert_eq!(layout.rects(Element::Strip).count(), 3);
}

#[test]
fn coords() {
    let m = data("mixed.csv");
    let mut flip = penguins(Geom::Bar, &[(X, "species"), (Fill, "species")]);
    flip.coord = Coord::Cartesian { flip: true, ratio: None, xlim: (None, None), ylim: (None, None) };
    check("coord_flip", &flip, &m);
    let mut polar = penguins(Geom::Bar, &[(X, "species"), (Fill, "species")]);
    polar.layers[0].params.width = Some(1.0);
    polar.coord = Coord::Polar { theta: Theta::X };
    check("coord_polar", &polar, &m);
    let mut pie = polar.clone();
    pie.coord = Coord::Polar { theta: Theta::Y };
    check("coord_polar_y", &pie, &m);
    let mut fixed = penguins(Geom::Point, &[(X, "bill_length_mm"), (Y, "bill_depth_mm")]);
    fixed.coord = Coord::Cartesian { flip: false, ratio: Some(1.0), xlim: (Some(40.0), Some(50.0)), ylim: (None, None) };
    check("coord_fixed_zoom", &fixed, &m);
}

#[test]
fn scales_palettes_labels_and_legends() {
    let m = data("mixed.csv");
    let mut spec = penguins(Geom::Point, &[(X, "bill_length_mm"), (Y, "body_mass_g"), (Color, "species"), (Shape, "species")]);
    spec.scales.y.transform = Transform::Log10;
    spec.scales.x.transform = Transform::Reverse;
    spec.scales.color = Palette::Brewer("Set1");
    spec.labels.title = "Title".into();
    spec.labels.subtitle = "Subtitle".into();
    spec.labels.caption = "Caption".into();
    spec.labels.color = Some("Species".into());
    spec.labels.shape = Some("Species".into());
    spec.theme.legend = LegendPosition::Bottom;
    check("scales_log_reverse_brewer_bottom", &spec, &m);

    let mut cont = penguins(Geom::Point, &[(X, "bill_length_mm"), (Y, "bill_depth_mm"), (Color, "body_mass_g")]);
    cont.scales.color = Palette::Viridis("magma");
    cont.scales.x.limits = (Some(40.0), None);
    cont.theme.legend = LegendPosition::Left;
    check("scales_viridis_limits_left", &cont, &m);
    cont.theme.legend = LegendPosition::None;
    let (_, layout) = render_with_layout(&cont, &m).unwrap();
    assert_eq!(layout.rects(Element::Legend).count(), 0);
}

#[test]
fn layout_hit_testing() {
    let mut spec = penguins(Geom::Point, &[(X, "bill_length_mm"), (Y, "bill_depth_mm"), (Color, "species")]);
    spec.labels.title = "T".into();
    let (_, layout) = render_with_layout(&spec, &data("mixed.csv")).unwrap();
    let center = |e| {
        let r = layout.rects(e).next().unwrap();
        ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0)
    };
    for e in [Element::Title, Element::XAxis, Element::YAxis, Element::Panel, Element::Legend] {
        let (x, y) = center(e);
        assert_eq!(layout.hit(x, y), Some(e), "{e:?}");
    }
    assert_eq!(layout.hit(spec.width / 2.0, spec.height - 20.0), Some(Element::XAxis));
}
