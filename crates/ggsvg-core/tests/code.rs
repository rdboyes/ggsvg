use ggsvg_core::code::{Language, generate};
use ggsvg_core::spec::SmoothMethod;
use ggsvg_core::{
    Aes, Channel, Coord, DataFrame, Facet, FacetScales, Geom, Layer, LayerMapping, LegendPosition, Palette, PlotSpec, Position, Theme,
    Theta, Transform,
};

use Channel::*;

fn data(name: &str) -> DataFrame {
    DataFrame::from_csv_path(format!("{}/../../examples/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

fn chart(geom: Geom, pairs: &[(Channel, &str)]) -> PlotSpec {
    PlotSpec::new(geom, pairs.iter().fold(Aes::new(), |a, (c, v)| a.with(*c, *v)))
}

fn code(spec: &PlotSpec, df: &DataFrame, language: Language) -> String {
    generate(spec, df, "data.csv", language).unwrap().text
}

/// Snapshots the code in every language.
fn check(name: &str, spec: &PlotSpec, df: &DataFrame) {
    for l in Language::ALL {
        insta::assert_snapshot!(format!("{name}_{}", l.extension()), code(spec, df, l));
    }
}

const BILLS: [(Channel, &str); 2] = [(X, "bill_length_mm"), (Y, "bill_depth_mm")];

#[test]
fn scatter_with_smooth() {
    let mut spec = chart(Geom::Point, &[BILLS[0], BILLS[1], (Color, "species")]);
    let mut smooth = Layer::new(Geom::Smooth);
    smooth.params.method = Some(SmoothMethod::Lm);
    *smooth.aes.get_mut(Color) = LayerMapping::Unmapped;
    smooth.params.color = Some("#222222".into());
    spec.layers.push(smooth);
    spec.labels.title = "Bills".into();
    spec.labels.caption = "Source: Palmer".into();
    check("scatter_with_smooth", &spec, &data("mixed.csv"));
}

#[test]
fn stacked_bars_flipped() {
    let mut spec = chart(Geom::Col, &[(X, "region"), (Y, "sales"), (Fill, "region")]);
    spec.layers[0].position = Position::Fill;
    spec.coord = Coord::Cartesian { flip: true, ratio: None, xlim: (None, None), ylim: (None, Some(0.5)) };
    spec.scales.fill = Palette::Brewer("Set2");
    spec.theme = Theme::news();
    check("stacked_bars_flipped", &spec, &data("series.csv"));
}

#[test]
fn histogram_and_density_in_panels() {
    let mut spec = chart(Geom::Histogram, &[(X, "bill_length_mm"), (Y, "bill_depth_mm"), (Fill, "species")]);
    spec.layers[0].params.bin_y = ggsvg_core::spec::BinY::Density;
    spec.layers.push(Layer::new(Geom::Density));
    spec.facet = Facet::Wrap { column: "species".into(), ncol: Some(1), scales: FacetScales::FreeY };
    spec.theme = Theme::dark();
    check("histogram_and_density_in_panels", &spec, &data("mixed.csv"));
}

#[test]
fn polar_bars() {
    let mut spec = chart(Geom::Bar, &[(X, "region"), (Fill, "region")]);
    spec.coord = Coord::Polar { theta: Theta::X };
    check("polar_bars", &spec, &data("series.csv"));
}

#[test]
fn log_axes_and_gradient() {
    let mut spec = chart(Geom::Point, &[(X, "body_mass_g"), (Y, "bill_depth_mm"), (Color, "bill_length_mm"), (Size, "body_mass_g")]);
    spec.scales.x.transform = Transform::Log10;
    spec.scales.x.limits = (Some(1000.0), None);
    spec.scales.color = Palette::Gradient2 { low: "#0000ff".into(), mid: "#ffffff".into(), high: "#ff0000".into(), midpoint: 45.0 };
    spec.theme = Theme::finance();
    check("log_axes_and_gradient", &spec, &data("mixed.csv"));
}

#[test]
fn themes_set_the_background_and_legend() {
    let df = data("mixed.csv");
    for theme in Theme::presets() {
        let mut spec = chart(Geom::Point, &[BILLS[0], BILLS[1], (Color, "species")]);
        spec.theme = theme.clone();
        for l in Language::ALL {
            let text = code(&spec, &df, l);
            assert!(text.contains(&theme.background), "{} {l:?}", theme.name);
            spec.theme.legend = LegendPosition::None;
            assert!(code(&spec, &df, l).contains("\"none\""), "{} {l:?}", theme.name);
            spec.theme.legend = theme.legend;
        }
    }
}

#[test]
fn odd_names_and_cells() {
    let csv = "a \"b\" \\c,$größe,if,,ok\n1,x,NA,p,\n2,X,b,q,3\n3,y,,p,4\n";
    let df = DataFrame::from_csv_reader(csv.as_bytes()).unwrap();
    let mut spec = chart(Geom::Point, &[(X, "a \"b\" \\c"), (Y, "ok"), (Color, "$größe"), (Shape, "if")]);
    spec.facet = Facet::Wrap { column: "column 4".into(), ncol: None, scales: FacetScales::Fixed };
    spec.labels.title = "$5 \\ \"six\"".into();
    check("odd_names_and_cells", &spec, &df);
}

#[test]
fn every_geom_is_written_in_every_language() {
    let (mixed, series) = (data("mixed.csv"), data("series.csv"));
    for geom in Geom::ALL {
        let mut pairs = vec![];
        for ch in geom.required() {
            let col = match ch {
                X | Xmin | Ymin if matches!(geom, Geom::Bar | Geom::Boxplot | Geom::Violin) => "species",
                X | Xmin | Label => "bill_length_mm",
                _ => "body_mass_g",
            };
            pairs.push((*ch, col));
        }
        if pairs.is_empty() || matches!(geom, Geom::Bar) {
            pairs = vec![(X, "species"), (Y, "body_mass_g")];
        }
        let spec = chart(geom, &pairs);
        for l in Language::ALL {
            let c = generate(&spec, &mixed, "data.csv", l).unwrap_or_else(|e| panic!("{geom:?}: {e}"));
            assert!(c.text.contains("geom_") || c.text.contains("stat_ecdf"), "{geom:?} {l:?}");
            for n in &c.notes {
                let first = n.split_whitespace().next().unwrap();
                assert!(c.text.contains(&format!("# - {first}")), "{geom:?} {l:?}: {n}");
            }
        }
    }
    // An unfinished chart has no code.
    assert!(generate(&chart(Geom::Point, &[(X, "week")]), &series, "data.csv", Language::R).is_err());
}

#[test]
fn layers_with_different_columns_share_a_scale() {
    let mut spec = chart(Geom::Point, &[BILLS[0], BILLS[1], (Color, "species")]);
    let mut text = Layer::new(Geom::Text);
    *text.aes.get_mut(Color) = LayerMapping::Column("island".into());
    *text.aes.get_mut(Label) = LayerMapping::Column("island".into());
    spec.layers.push(text);
    let csv = "species,island,bill_length_mm,bill_depth_mm\nb,c,1,2\na,d,2,1\n";
    let df = DataFrame::from_csv_reader(csv.as_bytes()).unwrap();
    assert!(code(&spec, &df, Language::R).contains(r#"limits = c("a", "b", "c", "d")"#));
    assert!(code(&spec, &df, Language::Python).contains(r#"limits=["a", "b", "c", "d"]"#));
    assert!(code(&spec, &df, Language::Julia).contains("# - Layers use different columns for color."));
}

#[test]
fn bins_ignore_the_limits_of_the_axis() {
    let mut spec = chart(Geom::Histogram, &[(X, "v")]);
    spec.layers[0].params.bins = 3;
    spec.scales.x.limits = (Some(0.0), Some(10.0));
    let df = DataFrame::from_csv_reader("v\n1\n3\n50\n".as_bytes()).unwrap();
    assert!(code(&spec, &df, Language::R).contains("binwidth = 1, boundary = 0.5"));
    assert!(code(&spec, &df, Language::Julia).contains("bins=3, boundary=0.5"));
}
