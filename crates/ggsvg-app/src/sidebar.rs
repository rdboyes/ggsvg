//! The "Chart" tab: options for the chart as a whole.

use eframe::egui;
use ggsvg_core::{Coord, Facet, FacetScales, LegendPosition, Theme, Theta};

use crate::app::App;
use crate::widgets::{self, chips, column_combo, note, row, section, text_row};
use crate::words::{self, Words};

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    section(ui, "Titles", true, |ui| titles(ui, app));
    section(ui, "Style", true, |ui| look(ui, app));
    section(ui, "Panels", true, |ui| facets(ui, app));
    section(ui, "Axes and shape", false, |ui| coords(ui, app));
    section(ui, "Size", false, |ui| {
        for (words, value, range) in [
            (("Width", "Width of the exported SVG"), &mut app.spec.width, 200.0..=3000.0),
            (("Height", "Height of the exported SVG"), &mut app.spec.height, 150.0..=3000.0),
        ] {
            row(ui, words, |ui| ui.add(egui::DragValue::new(value).range(range).suffix(" px")));
        }
    });
}

pub fn titles(ui: &mut egui::Ui, app: &mut App) {
    let l = &mut app.spec.labels;
    text_row(ui, ("Title", ""), &mut l.title, "None");
    text_row(ui, ("Subtitle", ""), &mut l.subtitle, "None");
    text_row(ui, ("Caption", "Small print below the chart, such as the data source"), &mut l.caption, "None");
}

fn look(ui: &mut egui::Ui, app: &mut App) {
    let theme = &mut app.spec.theme;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(7.0, 7.0);
        for preset in Theme::presets() {
            let selected = preset.name == theme.name;
            if widgets::theme_tile(ui, &preset, selected).clicked() && !selected {
                *theme = preset;
            }
        }
    });
    ui.add_space(4.0);
    note(ui, "Legend position");
    chips(ui, &mut theme.legend, &LegendPosition::ALL, words::legend_position);
}

#[derive(Clone, Copy, PartialEq)]
enum CoordKind {
    Cartesian,
    Flipped,
    Polar,
    PolarY,
}

fn coord_words(k: CoordKind) -> Words {
    match k {
        CoordKind::Cartesian => ("Standard", "ggplot2: coord_cartesian"),
        CoordKind::Flipped => ("Swap axes", "Puts x up the side and y along the bottom. ggplot2: coord_flip"),
        CoordKind::Polar => ("Circular", "x runs around the circle. ggplot2: coord_polar"),
        CoordKind::PolarY => ("Circular (y)", "y runs around the circle, as in a pie chart. ggplot2: coord_polar(theta = \"y\")"),
    }
}

fn coords(ui: &mut egui::Ui, app: &mut App) {
    let current = match app.spec.coord {
        Coord::Cartesian { flip: false, .. } => CoordKind::Cartesian,
        Coord::Cartesian { flip: true, .. } => CoordKind::Flipped,
        Coord::Polar { theta: Theta::X } => CoordKind::Polar,
        Coord::Polar { theta: Theta::Y } => CoordKind::PolarY,
    };
    let mut kind = current;
    chips(ui, &mut kind, &[CoordKind::Cartesian, CoordKind::Flipped, CoordKind::Polar, CoordKind::PolarY], coord_words);
    if kind != current {
        let (ratio, xlim, ylim) = match &app.spec.coord {
            Coord::Cartesian { ratio, xlim, ylim, .. } => (*ratio, *xlim, *ylim),
            Coord::Polar { .. } => (None, (None, None), (None, None)),
        };
        app.spec.coord = match kind {
            CoordKind::Cartesian => Coord::Cartesian { flip: false, ratio, xlim, ylim },
            CoordKind::Flipped => Coord::Cartesian { flip: true, ratio, xlim, ylim },
            CoordKind::Polar => Coord::Polar { theta: Theta::X },
            CoordKind::PolarY => Coord::Polar { theta: Theta::Y },
        };
    }
    if let Coord::Cartesian { ratio, .. } = &mut app.spec.coord {
        let words = ("Fixed ratio", "Length of one unit of y compared with one unit of x. ggplot2: coord_fixed(ratio)");
        widgets::opt_value(ui, words, ratio, 1.0, 0.01);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum FacetKind {
    None,
    Wrap,
    Grid,
}

fn facet_words(k: FacetKind) -> Words {
    match k {
        FacetKind::None => ("One panel", ""),
        FacetKind::Wrap => ("Split by column", "A small chart for each value. ggplot2: facet_wrap"),
        FacetKind::Grid => ("Rows × columns", "A grid of small charts from two columns. ggplot2: facet_grid"),
    }
}

pub fn facets(ui: &mut egui::Ui, app: &mut App) {
    let columns = widgets::all_columns(app.df.as_ref());
    let current = match app.spec.facet {
        Facet::None => FacetKind::None,
        Facet::Wrap { .. } => FacetKind::Wrap,
        Facet::Grid { .. } => FacetKind::Grid,
    };
    let mut kind = current;
    chips(ui, &mut kind, &[FacetKind::None, FacetKind::Wrap, FacetKind::Grid], facet_words);
    if kind != current {
        let first = app.spec.facet.columns().first().map(|s| s.to_string()).or_else(|| default_facet(app));
        let scales = app.spec.facet.scales();
        app.spec.facet = match (kind, first) {
            (FacetKind::Wrap, Some(column)) => Facet::Wrap { column, ncol: None, scales },
            (FacetKind::Grid, rows @ Some(_)) => Facet::Grid { rows, cols: None, scales },
            _ => Facet::None,
        };
    }
    let scales = match &mut app.spec.facet {
        Facet::None => return,
        Facet::Wrap { column, ncol, scales } => {
            let mut c = Some(column.clone());
            column_combo(ui, ("Split by", ""), true, &mut c, &columns);
            if let Some(c) = c {
                *column = c;
            }
            let mut n = ncol.unwrap_or(0);
            row(ui, ("Per row", "How many panels side by side. ggplot2: ncol"), |ui| {
                ui.add(egui::DragValue::new(&mut n).range(0..=12).custom_formatter(|v, _| if v == 0.0 { "Auto".into() } else { format!("{v}") }))
            });
            *ncol = (n > 0).then_some(n);
            scales
        }
        Facet::Grid { rows, cols, scales } => {
            column_combo(ui, ("Rows", ""), true, rows, &columns);
            column_combo(ui, ("Columns", ""), true, cols, &columns);
            scales
        }
    };
    note(ui, "Axis ranges in each panel");
    chips(ui, scales, &FacetScales::ALL, words::facet_scales);
    if let Facet::Grid { rows: None, cols: None, .. } = app.spec.facet {
        app.spec.facet = Facet::None;
    }
}

/// The column to split by first: a text one if there is one, since numbers can make a panel per row.
fn default_facet(app: &App) -> Option<String> {
    let columns = &app.df.as_ref()?.columns;
    columns.iter().find(|c| !c.is_numeric()).or(columns.first()).map(|c| c.name.clone())
}
