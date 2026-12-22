//! Left sidebar: options for the chart as a whole.

use eframe::egui;
use ggsvg_core::{Geom, Theme};

use crate::app::App;
use crate::widgets;

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    ui.heading("Chart");
    let (geom, theme) = (&mut app.spec.geom, &mut app.spec.theme);
    egui::Grid::new("chart").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
        ui.label("type");
        egui::ComboBox::from_id_salt("geom").selected_text(geom.name()).width(140.0).show_ui(ui, |ui| {
            for g in Geom::ALL {
                ui.selectable_value(geom, g, g.name());
            }
        });
        ui.end_row();
        ui.label("theme");
        egui::ComboBox::from_id_salt("theme").selected_text(theme.name).width(140.0).show_ui(ui, |ui| {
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
    });

    ui.add_space(8.0);
    ui.heading("Canvas");
    egui::Grid::new("canvas").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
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
