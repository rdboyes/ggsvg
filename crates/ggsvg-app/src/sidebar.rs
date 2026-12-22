//! Left sidebar: options for the chart as a whole — layers, theme, coordinates, facets, canvas.

use eframe::egui;
use ggsvg_core::{Coord, Element, Facet, FacetScales, Geom, Layer, LegendPosition, Theme, Theta};

use crate::app::App;
use crate::widgets::{self, enum_combo};

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    layers(ui, app);
    ui.add_space(10.0);
    ui.heading("Look");
    grid(ui, "look", |ui| {
        let theme = &mut app.spec.theme;
        ui.label("theme");
        egui::ComboBox::from_id_salt("theme").selected_text(theme.name).width(150.0).show_ui(ui, |ui| {
            for preset in Theme::presets() {
                let selected = preset.name == theme.name;
                if ui.selectable_label(selected, preset.name).clicked() && !selected {
                    // Match the window's own look to the plot's background.
                    ui.ctx().set_theme(if preset.dark { egui::Theme::Dark } else { egui::Theme::Light });
                    *theme = preset;
                }
            }
        });
        ui.end_row();
        ui.label("legend");
        enum_combo(ui, "legend-pos", &mut theme.legend, &LegendPosition::ALL, |p| p.name().to_owned());
        ui.end_row();
    });

    ui.add_space(10.0);
    ui.heading("Coordinates");
    coords(ui, app);

    ui.add_space(10.0);
    ui.heading("Facets");
    facets(ui, app);

    ui.add_space(10.0);
    ui.heading("Canvas");
    grid(ui, "canvas", |ui| {
        ui.label("width");
        ui.add(egui::DragValue::new(&mut app.spec.width).range(200.0..=3000.0).suffix(" px"));
        ui.end_row();
        ui.label("height");
        ui.add(egui::DragValue::new(&mut app.spec.height).range(150.0..=3000.0).suffix(" px"));
        ui.end_row();
    });

    if let Some(df) = &app.df {
        ui.add_space(8.0);
        egui::CollapsingHeader::new(format!("Data ({} rows)", df.nrows())).show(ui, |ui| widgets::data_table(ui, df));
    }
}

fn grid(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([8.0, 6.0]).show(ui, add);
}

/// A menu of every geom, grouped like ggplot's docs.
pub fn geom_menu(ui: &mut egui::Ui, mut pick: impl FnMut(Geom)) {
    for (group, geoms) in Geom::GROUPS {
        ui.menu_button(group, |ui| {
            for &g in geoms {
                if ui.button(g.name()).clicked() {
                    pick(g);
                    ui.close();
                }
            }
        });
    }
}

fn layers(ui: &mut egui::Ui, app: &mut App) {
    ui.horizontal(|ui| {
        ui.heading("Layers");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.menu_button("＋ Add", |ui| {
                geom_menu(ui, |g| {
                    app.spec.layers.push(Layer::new(g));
                    app.layer = app.spec.layers.len() - 1;
                    app.selected = Some(Element::Panel);
                });
            });
        });
    });
    ui.weak("Drawn in order: later layers on top.");
    ui.add_space(2.0);
    let n = app.spec.layers.len();
    let mut action: Option<(usize, i32)> = None; // (index, -1 up / +1 down / 0 delete)
    for i in 0..n {
        ui.horizontal(|ui| {
            let l = &app.spec.layers[i];
            let missing: Vec<&str> = l.missing(&app.spec.aes).map(|c| c.name()).collect();
            let mut text = egui::RichText::new(format!("{}. {}", i + 1, l.geom.name()));
            if !missing.is_empty() {
                text = text.italics();
            }
            let r = ui.selectable_label(app.layer == i && app.selected == Some(Element::Panel), text);
            let r = if missing.is_empty() { r } else { r.on_hover_text(format!("needs {}", missing.join(", "))) };
            if r.clicked() {
                app.layer = i;
                app.selected = Some(Element::Panel);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(n > 1, egui::Button::new("✕").small()).on_hover_text("Remove layer").clicked() {
                    action = Some((i, 0));
                }
                if ui.add_enabled(i + 1 < n, egui::Button::new("⏷").small()).on_hover_text("Move down (drawn earlier)").clicked() {
                    action = Some((i, 1));
                }
                if ui.add_enabled(i > 0, egui::Button::new("⏶").small()).on_hover_text("Move up (drawn later)").clicked() {
                    action = Some((i, -1));
                }
            });
        });
    }
    match action {
        Some((i, 0)) => {
            app.spec.layers.remove(i);
            app.layer = app.layer.min(app.spec.layers.len() - 1);
        }
        Some((i, d)) => {
            let j = (i as i32 + d) as usize;
            app.spec.layers.swap(i, j);
            app.layer = j;
        }
        None => {}
    }
}

#[derive(Clone, Copy, PartialEq)]
enum CoordKind {
    Cartesian,
    Flipped,
    Polar,
    PolarY,
}

fn coords(ui: &mut egui::Ui, app: &mut App) {
    let current = match app.spec.coord {
        Coord::Cartesian { flip: false, .. } => CoordKind::Cartesian,
        Coord::Cartesian { flip: true, .. } => CoordKind::Flipped,
        Coord::Polar { theta: Theta::X } => CoordKind::Polar,
        Coord::Polar { theta: Theta::Y } => CoordKind::PolarY,
    };
    let mut kind = current;
    grid(ui, "coord", |ui| {
        ui.label("system");
        enum_combo(ui, "coord-kind", &mut kind, &[CoordKind::Cartesian, CoordKind::Flipped, CoordKind::Polar, CoordKind::PolarY], |k| {
            match k {
                CoordKind::Cartesian => "cartesian",
                CoordKind::Flipped => "flipped (x ↔ y)",
                CoordKind::Polar => "polar (angle = x)",
                CoordKind::PolarY => "polar (angle = y)",
            }
            .to_owned()
        });
        ui.end_row();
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
            widgets::opt_value(ui, "fixed ratio", ratio, 1.0, 0.01);
        }
    });
    if let Coord::Cartesian { ratio: Some(_), .. } = app.spec.coord {
        ui.weak("Units of y per unit of x on the page.");
    }
}

#[derive(Clone, Copy, PartialEq)]
enum FacetKind {
    None,
    Wrap,
    Grid,
}

pub fn facets(ui: &mut egui::Ui, app: &mut App) {
    let columns = widgets::all_columns(app.df.as_ref());
    let current = match app.spec.facet {
        Facet::None => FacetKind::None,
        Facet::Wrap { .. } => FacetKind::Wrap,
        Facet::Grid { .. } => FacetKind::Grid,
    };
    let mut kind = current;
    grid(ui, "facet", |ui| {
        ui.label("split by");
        enum_combo(ui, "facet-kind", &mut kind, &[FacetKind::None, FacetKind::Wrap, FacetKind::Grid], |k| {
            match k {
                FacetKind::None => "nothing",
                FacetKind::Wrap => "one column (wrap)",
                FacetKind::Grid => "rows × columns (grid)",
            }
            .to_owned()
        });
        ui.end_row();
        if kind != current {
            let first = app.spec.facet.columns().first().map(|s| s.to_string());
            let scales = app.spec.facet.scales();
            app.spec.facet = match kind {
                FacetKind::None => Facet::None,
                FacetKind::Wrap => match first.or_else(|| columns.first().cloned()) {
                    Some(column) => Facet::Wrap { column, ncol: None, scales },
                    None => Facet::None,
                },
                FacetKind::Grid => Facet::Grid { rows: first.or_else(|| columns.first().cloned()), cols: None, scales },
            };
        }
        match &mut app.spec.facet {
            Facet::None => {}
            Facet::Wrap { column, ncol, scales } => {
                let mut c = Some(column.clone());
                widgets::column_combo(ui, "column", true, &mut c, &columns);
                if let Some(c) = c {
                    *column = c;
                }
                ui.label("columns");
                let mut n = ncol.unwrap_or(0);
                ui.add(egui::DragValue::new(&mut n).range(0..=12).custom_formatter(|v, _| if v == 0.0 { "auto".into() } else { format!("{v}") }));
                *ncol = (n > 0).then_some(n);
                ui.end_row();
                ui.label("scales");
                enum_combo(ui, "facet-scales", scales, &FacetScales::ALL, |s| s.name().to_owned());
                ui.end_row();
            }
            Facet::Grid { rows, cols, scales } => {
                widgets::column_combo(ui, "rows", true, rows, &columns);
                widgets::column_combo(ui, "columns", true, cols, &columns);
                ui.label("scales");
                enum_combo(ui, "facet-scales", scales, &FacetScales::ALL, |s| s.name().to_owned());
                ui.end_row();
            }
        }
    });
    if let Facet::Grid { rows: None, cols: None, .. } = app.spec.facet {
        app.spec.facet = Facet::None;
    }
}
