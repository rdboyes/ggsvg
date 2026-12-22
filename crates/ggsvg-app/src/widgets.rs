//! Small reusable controls. Row helpers assume they are inside an `egui::Grid` and end the row.

use eframe::egui;
use ggsvg_core::color::Rgb;
use ggsvg_core::{Channel, DataFrame, Geom, LayerMapping, PlotSpec};

/// Columns every layer using `channel` accepts (for plot-level mappings).
pub fn plot_columns(df: Option<&DataFrame>, spec: &PlotSpec, channel: Channel) -> Vec<String> {
    df.iter().flat_map(|df| &df.columns).filter(|c| spec.accepts(channel, c.is_numeric())).map(|c| c.name.clone()).collect()
}

/// Columns a single geom accepts on `channel`.
pub fn geom_columns(df: Option<&DataFrame>, geom: Geom, channel: Channel) -> Vec<String> {
    df.iter().flat_map(|df| &df.columns).filter(|c| geom.accepts(channel, c.is_numeric())).map(|c| c.name.clone()).collect()
}

pub fn all_columns(df: Option<&DataFrame>) -> Vec<String> {
    df.iter().flat_map(|df| &df.columns).map(|c| c.name.clone()).collect()
}

/// A row with a ComboBox choosing one of `columns` (or none), greyed out when `enabled` is false.
pub fn column_combo(ui: &mut egui::Ui, label: &str, enabled: bool, value: &mut Option<String>, columns: &[String]) {
    ui.label(label);
    ui.add_enabled_ui(enabled, |ui| {
        egui::ComboBox::from_id_salt(("column", label)).selected_text(value.as_deref().unwrap_or("—")).width(160.0).show_ui(ui, |ui| {
            ui.selectable_value(value, None, "—");
            for c in columns {
                ui.selectable_value(value, Some(c.clone()), c);
            }
        })
    })
    .response
    .on_disabled_hover_text("Not used by any layer");
    ui.end_row();
}

/// A row choosing a layer's mapping: the plot's (inherited), none, or a column of its own.
pub fn layer_mapping(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, label: &str, value: &mut LayerMapping, plot: Option<&str>, columns: &[String]) {
    ui.label(label);
    let inherit = match plot {
        Some(c) => format!("{c} (plot)"),
        None => "— (plot)".into(),
    };
    let shown = match value {
        LayerMapping::Inherit => inherit.clone(),
        LayerMapping::Unmapped => "none".into(),
        LayerMapping::Column(c) => c.clone(),
    };
    egui::ComboBox::from_id_salt(id).selected_text(shown).width(160.0).show_ui(ui, |ui| {
        ui.selectable_value(value, LayerMapping::Inherit, inherit);
        ui.selectable_value(value, LayerMapping::Unmapped, "none");
        for c in columns {
            ui.selectable_value(value, LayerMapping::Column(c.clone()), c);
        }
    });
    ui.end_row();
}

/// A text field whose empty state means "use the default", shown as the hint.
pub fn label_override(ui: &mut egui::Ui, label: &str, value: &mut Option<String>, default: Option<&str>) {
    ui.label(label);
    let mut text = value.clone().unwrap_or_default();
    let edit = egui::TextEdit::singleline(&mut text).hint_text(default.unwrap_or(""));
    if ui.add(edit).changed() {
        *value = (!text.is_empty()).then_some(text);
    }
    ui.end_row();
}

/// A color button for an optional color; `None` shows (and means) `default`. Returns true if changed.
pub fn color_button(ui: &mut egui::Ui, value: &mut Option<String>, default: Option<&str>) {
    let current = value.as_deref().or(default);
    let mut rgb = current.and_then(Rgb::parse).map_or([128, 128, 128], |c| [c.0, c.1, c.2]);
    if current.is_none() {
        ui.weak("none");
    }
    if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
        *value = Some(Rgb(rgb[0], rgb[1], rgb[2]).hex());
    }
    if value.is_some() && ui.small_button("↺").on_hover_text("Back to the default").clicked() {
        *value = None;
    }
}

/// A slider for an optional number; `None` shows `default`.
pub fn opt_slider(ui: &mut egui::Ui, value: &mut Option<f64>, default: f64, range: std::ops::RangeInclusive<f64>, decimals: usize) {
    let mut v = value.unwrap_or(default);
    if ui.add(egui::Slider::new(&mut v, range).fixed_decimals(decimals)).changed() {
        *value = Some(v);
    }
    if value.is_some() && ui.small_button("↺").on_hover_text("Back to the default").clicked() {
        *value = None;
    }
}

/// An optional number: a checkbox to set it, then a drag value.
pub fn opt_value(ui: &mut egui::Ui, label: &str, value: &mut Option<f64>, default: f64, speed: f64) {
    ui.label(label);
    ui.horizontal(|ui| {
        let mut on = value.is_some();
        if ui.checkbox(&mut on, "").changed() {
            *value = on.then_some(value.unwrap_or(default));
        }
        match value {
            Some(v) => {
                ui.add(egui::DragValue::new(v).speed(speed));
            }
            None => {
                ui.weak("auto");
            }
        }
    });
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

/// A combo over `options` by name.
pub fn enum_combo<T: PartialEq + Copy>(ui: &mut egui::Ui, id: impl std::hash::Hash + std::fmt::Debug, value: &mut T, options: &[T], name: impl Fn(T) -> String) {
    egui::ComboBox::from_id_salt(id).selected_text(name(*value)).width(160.0).show_ui(ui, |ui| {
        for &o in options {
            ui.selectable_value(value, o, name(o));
        }
    });
}
