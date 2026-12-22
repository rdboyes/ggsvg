use ggsvg_core::{Aes, DataFrame, Geom, PlotSpec, render};

fn data(name: &str) -> DataFrame {
    let path = format!("{}/../../examples/data/{name}", env!("CARGO_MANIFEST_DIR"));
    DataFrame::from_csv_path(path).unwrap()
}

fn aes(x: &str, y: &str) -> Aes {
    Aes { x: Some(x.into()), y: Some(y.into()), ..Aes::default() }
}

/// Renders, checks the output parses as SVG, and snapshots it.
fn check(name: &str, spec: &PlotSpec, df: &DataFrame) {
    let svg = render(spec, df).unwrap();
    usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).expect("valid SVG");
    insta::assert_snapshot!(name, svg);
}

#[test]
fn scatter_two_columns() {
    let spec = PlotSpec { aes: aes("height_cm", "weight_kg"), title: "Height vs weight".into(), ..PlotSpec::default() };
    check("scatter_two_columns", &spec, &data("two_col.csv"));
}

#[test]
fn text_column_on_axis_is_an_error() {
    let spec = PlotSpec { aes: aes("species", "bill_depth_mm"), ..PlotSpec::default() };
    assert!(render(&spec, &data("mixed.csv")).is_err());
}

#[test]
fn missing_mapping_is_an_error() {
    assert!(render(&PlotSpec::default(), &data("two_col.csv")).is_err());
}

#[test]
fn scatter_chosen_columns_of_three() {
    let spec = PlotSpec { aes: aes("time_s", "pressure_kpa"), x_label: Some("Time (s)".into()), ..PlotSpec::default() };
    check("scatter_chosen_columns_of_three", &spec, &data("three_col.csv"));
}

#[test]
fn categorical_color() {
    let spec = PlotSpec {
        aes: Aes { color: Some("species".into()), ..aes("bill_length_mm", "bill_depth_mm") },
        ..PlotSpec::default()
    };
    check("categorical_color", &spec, &data("mixed.csv"));
}

#[test]
fn continuous_color_size_alpha() {
    let spec = PlotSpec {
        aes: Aes {
            color: Some("body_mass_g".into()),
            size: Some("body_mass_g".into()),
            alpha: Some("bill_depth_mm".into()),
            ..aes("bill_length_mm", "bill_depth_mm")
        },
        ..PlotSpec::default()
    };
    check("continuous_color_size_alpha", &spec, &data("mixed.csv"));
}

#[test]
fn text_column_on_size_is_an_error() {
    let spec = PlotSpec { aes: Aes { size: Some("species".into()), ..aes("bill_length_mm", "bill_depth_mm") }, ..PlotSpec::default() };
    assert!(render(&spec, &data("mixed.csv")).is_err());
}

#[test]
fn line_grouped_by_color() {
    let spec = PlotSpec {
        geom: Geom::Line,
        aes: Aes { color: Some("region".into()), ..aes("week", "sales") },
        ..PlotSpec::default()
    };
    check("line_grouped_by_color", &spec, &data("series.csv"));
}

#[test]
fn histogram_stacked() {
    let spec = PlotSpec {
        geom: Geom::Histogram,
        aes: Aes { x: Some("body_mass_g".into()), color: Some("species".into()), ..Aes::default() },
        ..PlotSpec::default()
    };
    check("histogram_stacked", &spec, &data("mixed.csv"));
}

#[test]
fn histogram_ignores_y_and_rejects_numeric_color() {
    let mut spec = PlotSpec { geom: Geom::Histogram, aes: aes("body_mass_g", "species"), ..PlotSpec::default() };
    assert!(render(&spec, &data("mixed.csv")).is_ok(), "y is not used by histograms");
    spec.aes.color = Some("bill_depth_mm".into());
    assert!(render(&spec, &data("mixed.csv")).is_err());
}

#[test]
fn every_theme_preset() {
    for theme in ggsvg_core::Theme::presets() {
        let name = theme.name.to_lowercase();
        let spec = PlotSpec {
            aes: Aes { color: Some("species".into()), ..aes("bill_length_mm", "bill_depth_mm") },
            title: format!("{} theme", theme.name),
            theme,
            ..PlotSpec::default()
        };
        check(&format!("theme_{name}"), &spec, &data("mixed.csv"));
    }
}

#[test]
fn top_legend_with_gradient_and_size() {
    for theme in [ggsvg_core::Theme::news(), ggsvg_core::Theme::finance()] {
        let name = format!("top_legend_{}", theme.name.to_lowercase());
        let spec = PlotSpec {
            aes: Aes {
                color: Some("body_mass_g".into()),
                size: Some("bill_depth_mm".into()),
                ..aes("bill_length_mm", "bill_depth_mm")
            },
            title: "Bill shape".into(),
            theme,
            ..PlotSpec::default()
        };
        check(&name, &spec, &data("mixed.csv"));
    }
}

#[test]
fn layout_hit_testing() {
    use ggsvg_core::{Element, render_with_layout};
    let spec = PlotSpec {
        aes: Aes { color: Some("species".into()), ..aes("bill_length_mm", "bill_depth_mm") },
        title: "T".into(),
        ..PlotSpec::default()
    };
    let (_, layout) = render_with_layout(&spec, &data("mixed.csv")).unwrap();
    let center = |e| {
        let r = layout.rects(e).next().unwrap();
        ((r.x0 + r.x1) / 2.0, (r.y0 + r.y1) / 2.0)
    };
    for e in [Element::Title, Element::XAxis, Element::YAxis, Element::Panel, Element::Legend] {
        let (x, y) = center(e);
        assert_eq!(layout.hit(x, y), Some(e), "{e:?}");
    }
    assert_eq!(layout.hit(spec.width / 2.0, spec.height - 5.0), Some(Element::XAxis));
}
