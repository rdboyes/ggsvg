//! Small reusable controls. Row helpers assume they are inside an `egui::Grid` and end the row.

use eframe::egui;
use ggsvg_core::{Channel, DataFrame, Geom};

/// Columns that can be mapped to `channel` for `geom`.
pub fn accepted_columns(df: Option<&DataFrame>, geom: Geom, channel: Channel) -> Vec<String> {
    df.iter()
        .flat_map(|df| &df.columns)
        .filter(|c| geom.accepts(channel, c.is_numeric()))
        .map(|c| c.name.clone())
        .collect()
}

/// A row with a ComboBox choosing one of `columns` (or none), greyed out when `enabled` is false.
pub fn column_combo(ui: &mut egui::Ui, label: &str, enabled: bool, value: &mut Option<String>, columns: &[String]) {
    ui.label(label);
    ui.add_enabled_ui(enabled, |ui| {
        egui::ComboBox::from_id_salt(label)
            .selected_text(value.as_deref().unwrap_or("—"))
            .width(160.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(value, None, "—");
                for c in columns {
                    ui.selectable_value(value, Some(c.clone()), c);
                }
            })
    })
    .response
    .on_disabled_hover_text("Not used by this chart type");
    ui.end_row();
}

/// A text field whose empty state means "use the column name", shown as the hint.
pub fn label_override(ui: &mut egui::Ui, label: &str, value: &mut Option<String>, default: Option<&str>) {
    ui.label(label);
    let mut text = value.clone().unwrap_or_default();
    let edit = egui::TextEdit::singleline(&mut text).hint_text(default.unwrap_or(""));
    if ui.add(edit).changed() {
        *value = (!text.is_empty()).then_some(text);
    }
    ui.end_row();
}

const PREVIEW_ROWS: usize = 20;

pub fn data_table(ui: &mut egui::Ui, df: &DataFrame) {
    egui::ScrollArea::horizontal().show(ui, |ui| {
        egui::Grid::new("data").striped(true).show(ui, |ui| {
            for c in &df.columns {
                ui.strong(&c.name).on_hover_text(if c.is_numeric() { "numeric" } else { "text" });
            }
            ui.end_row();
            for i in 0..df.nrows().min(PREVIEW_ROWS) {
                for c in &df.columns {
                    ui.label(c.cell(i));
                }
                ui.end_row();
            }
        });
    });
    if df.nrows() > PREVIEW_ROWS {
        ui.weak(format!("… {} more rows", df.nrows() - PREVIEW_ROWS));
    }
}

/// A row choosing a column for an aesthetic, or "constant" with `constant_ui` to set its value.
pub fn aesthetic_combo(
    ui: &mut egui::Ui,
    label: &str,
    mappable: bool,
    value: &mut Option<String>,
    columns: &[String],
    constant_ui: impl FnOnce(&mut egui::Ui),
) {
    ui.label(label);
    ui.vertical(|ui| {
        let shown = if mappable { value.clone().unwrap_or_else(|| "constant".into()) } else { "constant".into() };
        ui.add_enabled_ui(mappable, |ui| {
            egui::ComboBox::from_id_salt(label).selected_text(shown).width(160.0).show_ui(ui, |ui| {
                ui.selectable_value(value, None, "constant");
                for c in columns {
                    ui.selectable_value(value, Some(c.clone()), c);
                }
            })
        })
        .response
        .on_disabled_hover_text("Not used by this chart type");
        if value.is_none() || !mappable {
            ui.horizontal(constant_ui);
        }
    });
    ui.end_row();
}
