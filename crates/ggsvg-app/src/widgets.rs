//! Small reusable controls, laid out as rows with the label on the left.

use eframe::egui::{self, Color32, Sense, StrokeKind};
use ggsvg_core::color::Rgb;
use ggsvg_core::{Channel, DataFrame, Geom, LayerMapping, Palette, PlotSpec, Theme, palette};

use crate::words::{self, Words};
use crate::style;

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

const LABEL_WIDTH: f32 = 92.0;

/// A label (with a tooltip, unless empty) and the control it names, which gets the remaining width.
pub fn row<R>(ui: &mut egui::Ui, (label, tip): Words, control: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        let height = ui.spacing().interact_size.y;
        ui.allocate_ui_with_layout(egui::vec2(LABEL_WIDTH, height), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(LABEL_WIDTH);
            let l = ui.add(egui::Label::new(egui::RichText::new(label).color(style::WEAK)).truncate());
            if !tip.is_empty() {
                l.on_hover_text(tip);
            }
        });
        // Leave room for a slider's value and the reset button.
        ui.spacing_mut().slider_width = (ui.available_width() - 84.0).max(40.0);
        control(ui)
    })
    .inner
}

/// A collapsible group of options.
pub fn section(ui: &mut egui::Ui, title: &str, open: bool, body: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(style::bold(title)).default_open(open).show_unindented(ui, |ui| {
        ui.add_space(2.0);
        body(ui);
        ui.add_space(6.0);
    });
    ui.separator();
}

/// A heading within the options panel.
pub fn subheading(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.label(style::bold(title));
}

pub fn note(ui: &mut egui::Ui, text: impl Into<String>) {
    ui.label(egui::RichText::new(text).small().color(style::WEAK));
}

/// A combo box filling the rest of its row.
fn combo(id: impl std::hash::Hash + std::fmt::Debug, ui: &egui::Ui, selected: impl Into<String>) -> egui::ComboBox<'static> {
    egui::ComboBox::from_id_salt(id).selected_text(selected.into()).width(ui.available_width()).truncate()
}

/// A row choosing one of `columns`, or none.
pub fn column_combo(ui: &mut egui::Ui, words: Words, enabled: bool, value: &mut Option<String>, columns: &[String]) {
    row(ui, words, |ui| {
        ui.add_enabled_ui(enabled, |ui| {
            combo(("column", words.0), ui, value.as_deref().unwrap_or("None")).show_ui(ui, |ui| {
                ui.selectable_value(value, None, "None");
                for c in columns {
                    ui.selectable_value(value, Some(c.clone()), c);
                }
            })
        })
        .response
        .on_disabled_hover_text("Not used by any layer");
    });
}

/// A row choosing a layer's mapping: the chart's (inherited), none, or a column of its own.
pub fn layer_mapping(ui: &mut egui::Ui, words: Words, value: &mut LayerMapping, plot: Option<&str>, columns: &[String]) {
    let inherit = match plot {
        Some(c) => format!("Same as chart ({c})"),
        None => "Same as chart".into(),
    };
    let shown = match value {
        LayerMapping::Inherit => plot.map_or_else(|| "None".into(), str::to_owned),
        LayerMapping::Unmapped => "None".into(),
        LayerMapping::Column(c) => format!("{c} (this layer)"),
    };
    row(ui, words, |ui| {
        combo(("map", words.0), ui, shown).show_ui(ui, |ui| {
            ui.selectable_value(value, LayerMapping::Inherit, inherit);
            ui.selectable_value(value, LayerMapping::Unmapped, "None");
            for c in columns {
                ui.selectable_value(value, LayerMapping::Column(c.clone()), c);
            }
        });
    });
}

/// A text field whose empty state means "use the default", shown as the hint.
pub fn label_override(ui: &mut egui::Ui, words: Words, value: &mut Option<String>, default: Option<&str>) {
    let mut text = value.clone().unwrap_or_default();
    if text_row(ui, words, &mut text, default.unwrap_or("")) {
        *value = (!text.is_empty()).then_some(text);
    }
}

/// A text field filling the rest of its row. Returns true if changed.
pub fn text_row(ui: &mut egui::Ui, words: Words, text: &mut String, hint: &str) -> bool {
    row(ui, words, |ui| {
        let edit = egui::TextEdit::singleline(text).hint_text(hint).desired_width(f32::INFINITY).margin(egui::vec2(8.0, 5.0));
        ui.add(edit).changed()
    })
}

/// A color button for an optional color; `None` shows (and means) `default`.
pub fn color_button(ui: &mut egui::Ui, value: &mut Option<String>, default: Option<&str>) {
    let current = value.as_deref().or(default);
    let mut rgb = current.and_then(Rgb::parse).map_or([128, 128, 128], |c| [c.0, c.1, c.2]);
    if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
        *value = Some(Rgb(rgb[0], rgb[1], rgb[2]).hex());
    }
    if value.is_none() && default.is_none() {
        ui.weak("None");
    }
    if value.is_some() && reset_button(ui) {
        *value = None;
    }
}

fn reset_button(ui: &mut egui::Ui) -> bool {
    ui.add(egui::Button::new("↺").frame(false)).on_hover_text("Back to automatic").clicked()
}

/// A slider for an optional number; `None` shows `default`.
pub fn opt_slider(ui: &mut egui::Ui, words: Words, value: &mut Option<f64>, default: f64, range: std::ops::RangeInclusive<f64>, decimals: usize) {
    row(ui, words, |ui| {
        let mut v = value.unwrap_or(default);
        if ui.add(egui::Slider::new(&mut v, range).fixed_decimals(decimals)).changed() {
            *value = Some(v);
        }
        if value.is_some() && reset_button(ui) {
            *value = None;
        }
    });
}

/// An optional number: "Auto" until clicked, then a number starting at `default`.
pub fn opt_value(ui: &mut egui::Ui, words: Words, value: &mut Option<f64>, default: f64, speed: f64) {
    row(ui, words, |ui| match value {
        None => {
            if ui.button("Auto").on_hover_text("Click to set a number").clicked() {
                *value = Some(default);
            }
        }
        Some(v) => {
            ui.add(egui::DragValue::new(v).speed(speed).max_decimals(4)).on_hover_text("Drag to change, or click to type");
            if reset_button(ui) {
                *value = None;
            }
        }
    });
}

pub fn drag_row(ui: &mut egui::Ui, words: Words, value: &mut f64, speed: f64) {
    row(ui, words, |ui| ui.add(egui::DragValue::new(value).speed(speed)).on_hover_text("Drag to change, or click to type"));
}

pub fn check_row(ui: &mut egui::Ui, words: Words, value: &mut bool) {
    row(ui, words, |ui| ui.checkbox(value, ""));
}

const PREVIEW_ROWS: usize = 200;

pub fn data_table(ui: &mut egui::Ui, df: &DataFrame) {
    egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
        egui::Grid::new("data").striped(true).spacing([20.0, 6.0]).show(ui, |ui| {
            for c in &df.columns {
                ui.label(style::bold(&c.name).color(style::column_color(c.is_numeric()))).on_hover_text(if c.is_numeric() { "Numbers" } else { "Text" });
            }
            ui.end_row();
            for i in 0..df.nrows().min(PREVIEW_ROWS) {
                for c in &df.columns {
                    ui.label(c.cell(i));
                }
                ui.end_row();
            }
        });
        if df.nrows() > PREVIEW_ROWS {
            ui.weak(format!("… {} more rows", df.nrows() - PREVIEW_ROWS));
        }
    });
}

/// A combo over `options` by name.
pub fn enum_combo<T: PartialEq + Copy, S: Into<String>>(ui: &mut egui::Ui, words: Words, value: &mut T, options: &[T], name: impl Fn(T) -> S) {
    row(ui, words, |ui| {
        combo(("enum", words.0), ui, name(*value)).show_ui(ui, |ui| {
            for &o in options {
                ui.selectable_value(value, o, name(o).into());
            }
        });
    });
}

/// Every option visible at once, wrapping as needed: for short lists.
pub fn chips<T: PartialEq + Copy>(ui: &mut egui::Ui, value: &mut T, options: &[T], words: impl Fn(T) -> Words) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for &o in options {
            let (label, tip) = words(o);
            let r = chip(ui, label, *value == o);
            if r.clicked() {
                *value = o;
            }
            if !tip.is_empty() {
                r.on_hover_text(tip);
            }
        }
    });
}

pub fn chip(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let fill = if selected { style::ACCENT_BG } else { style::RAISED };
    let r = ui.add(egui::Button::new(label).selected(selected).fill(fill));
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    r
}

fn hex(color: &str) -> Color32 {
    Rgb::parse(color).map_or(Color32::GRAY, |c| Color32::from_rgb(c.0, c.1, c.2))
}

/// A small sketch of a plot theme in its own colors.
pub fn theme_tile(ui: &mut egui::Ui, theme: &Theme, selected: bool) -> egui::Response {
    let (rect, r) = ui.allocate_exact_size(egui::vec2(60.0, 60.0), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, format!("Style: {}", theme.name)));
    let page = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), 42.0));
    let p = ui.painter();
    p.rect_filled(page, 5.0, hex(&theme.background));
    let panel = page.shrink(7.0);
    p.rect_filled(panel, 0.0, hex(&theme.panel_background));
    if let (Some(grid), true) = (&theme.grid, theme.grid_y) {
        for t in [0.2, 0.5, 0.8] {
            p.hline(panel.x_range(), panel.top() + t * panel.height(), egui::Stroke::new(1.0, hex(grid)));
        }
    }
    for (i, h) in [0.5, 0.9, 0.7].into_iter().enumerate() {
        let x = panel.left() + 5.0 + i as f32 * 13.0;
        let bar = egui::Rect::from_min_max(egui::pos2(x, panel.bottom() - h * panel.height()), egui::pos2(x + 9.0, panel.bottom()));
        p.rect_filled(bar, 0.0, theme.palette.get(i).map_or(Color32::GRAY, |c| hex(c)));
    }
    if let Some(axis) = &theme.axis_line {
        p.hline(panel.x_range(), panel.bottom(), egui::Stroke::new(1.0, hex(axis)));
    }
    let border = if selected {
        egui::Stroke::new(2.0, style::ACCENT)
    } else if r.hovered() {
        egui::Stroke::new(1.0, style::WEAK)
    } else {
        egui::Stroke::new(1.0, style::BORDER)
    };
    p.rect_stroke(page, 5.0, border, StrokeKind::Outside);
    let text = if selected || r.hovered() { Color32::WHITE } else { style::WEAK };
    p.text(egui::pos2(rect.center().x, rect.bottom() - 6.0), egui::Align2::CENTER_CENTER, theme.name, egui::FontId::proportional(11.0), text);
    r
}

/// Whether two palettes are the same choice, whatever colors a custom gradient is set to.
fn same_palette(a: &Palette, b: &Palette) -> bool {
    match (a, b) {
        (Palette::Gradient { .. }, Palette::Gradient { .. }) | (Palette::Gradient2 { .. }, Palette::Gradient2 { .. }) => true,
        _ => a == b,
    }
}

/// A row choosing a palette from pictures of its colors.
pub fn palette_combo(ui: &mut egui::Ui, id: Channel, value: &mut Palette, theme: &Theme, numeric: bool) {
    row(ui, ("Palette", "ggplot2: scale_color_* and scale_fill_*"), |ui| {
        combo(("palette", id), ui, words::palette(value)).show_ui(ui, |ui| {
            for p in palette::choices(!numeric) {
                let selected = same_palette(value, &p);
                if swatch(ui, &p, theme, numeric, selected).clicked() && !selected {
                    *value = p;
                }
            }
        });
    });
}

fn swatch(ui: &mut egui::Ui, p: &Palette, theme: &Theme, numeric: bool, selected: bool) -> egui::Response {
    const WIDTH: f32 = 72.0;
    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(180.0), 24.0), Sense::click());
    let name = words::palette(p);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, &name));
    if selected || r.hovered() {
        ui.painter().rect_filled(rect, 5.0, if selected { style::ACCENT_BG } else { style::RAISED_HOVER });
    }
    let colors = if numeric { palette::colorbar_stops(p, theme, (-1.0, 1.0)) } else { palette::discrete(p, theme, 6) };
    let w = WIDTH / colors.len() as f32;
    for (i, c) in colors.iter().enumerate() {
        let min = egui::pos2(rect.left() + 6.0 + i as f32 * w, rect.top() + 6.0);
        ui.painter().rect_filled(egui::Rect::from_min_size(min, egui::vec2(w + 0.3, 12.0)), 0.0, hex(c));
    }
    ui.painter().text(
        egui::pos2(rect.left() + WIDTH + 16.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        name,
        egui::FontId::proportional(13.0),
        style::TEXT,
    );
    r
}
