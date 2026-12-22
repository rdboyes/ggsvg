//! Right sidebar: options for whichever chart element is selected.

use eframe::egui;
use ggsvg_core::color::Rgb;
use ggsvg_core::{Channel, Element, Geom};

use crate::app::App;
use crate::widgets::{accepted_columns, aesthetic_combo, column_combo, label_override};

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let Some(element) = app.selected else {
        ui.heading("Options");
        ui.add_space(4.0);
        ui.label("Click part of the chart — the title, an axis, the plot area or the legend — to edit it here.");
        ui.add_space(6.0);
        ui.weak("Drag a column from the bar above onto an axis to plot it, or onto the plot area to map it to color, alpha or size.");
        return;
    };
    ui.horizontal(|ui| {
        ui.heading(match element {
            Element::Title => "Title",
            Element::XAxis => "X axis",
            Element::YAxis => "Y axis",
            Element::Panel => "Marks",
            Element::Legend => "Legend",
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("✕").on_hover_text("Deselect").clicked() {
                app.selected = None;
            }
        });
    });
    ui.add_space(4.0);
    match element {
        Element::Title => title(ui, app),
        Element::XAxis => axis(ui, app, Channel::X),
        Element::YAxis => axis(ui, app, Channel::Y),
        Element::Panel => marks(ui, app),
        Element::Legend => legend(ui, app),
    }
}

fn grid(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([8.0, 6.0]).show(ui, add);
}

fn title(ui: &mut egui::Ui, app: &mut App) {
    grid(ui, "title", |ui| {
        ui.label("text");
        ui.add(egui::TextEdit::singleline(&mut app.spec.title).hint_text("No title"));
        ui.end_row();
    });
}

fn axis(ui: &mut egui::Ui, app: &mut App, channel: Channel) {
    let geom = app.spec.geom;
    let columns = accepted_columns(app.df.as_ref(), geom, channel);
    if !geom.uses(channel) {
        ui.label(format!("A {} shows counts on this axis.", geom.name().to_lowercase()));
        ui.add_space(4.0);
    }
    grid(ui, "axis", |ui| {
        column_combo(ui, "column", geom.uses(channel), app.spec.aes.get_mut(channel), &columns);
        let (label, default) = match channel {
            Channel::X => (&mut app.spec.x_label, app.spec.aes.x.as_deref()),
            _ => (&mut app.spec.y_label, if geom.uses(Channel::Y) { app.spec.aes.y.as_deref() } else { Some("count") }),
        };
        label_override(ui, "label", label, default);
    });
}

/// Mapping-or-constant rows for each aesthetic the geom uses, plus geom settings.
fn marks(ui: &mut egui::Ui, app: &mut App) {
    let geom = app.spec.geom;
    ui.weak(geom.name());
    ui.add_space(4.0);
    grid(ui, "marks", |ui| {
        aesthetics(ui, app, true);
        let k = &mut app.spec.constants;
        match geom {
            Geom::Line => {
                ui.label("line width");
                ui.add(egui::Slider::new(&mut k.line_width, 0.5..=8.0).suffix(" px").fixed_decimals(1));
                ui.end_row();
            }
            Geom::Histogram => {
                ui.label("bins");
                ui.add(egui::Slider::new(&mut k.bins, 2..=100));
                ui.end_row();
            }
            Geom::Point => {}
        }
    });
}

fn legend(ui: &mut egui::Ui, app: &mut App) {
    let any = Channel::AESTHETICS.iter().any(|&c| app.spec.geom.uses(c) && app.spec.aes.get(c).is_some());
    if !any {
        ui.label("No columns are mapped to color, alpha or size, so there is no legend.");
        return;
    }
    ui.weak("Each mapped aesthetic gets a legend.");
    ui.add_space(4.0);
    grid(ui, "legend", |ui| aesthetics(ui, app, false));
}

/// Rows for color/alpha/size. With `all`, unmapped ones are shown with their constant value too.
fn aesthetics(ui: &mut egui::Ui, app: &mut App, all: bool) {
    let geom = app.spec.geom;
    let df = app.df.as_ref();
    let theme_mark = app.spec.theme.mark.clone();
    let (aes, k) = (&mut app.spec.aes, &mut app.spec.constants);
    for ch in Channel::AESTHETICS {
        // Size has no constant for lines/bars (line width and bars are set elsewhere).
        let shown = if all { geom.uses(ch) || ch != Channel::Size } else { geom.uses(ch) && aes.get(ch).is_some() };
        if !shown {
            continue;
        }
        let columns = accepted_columns(df, geom, ch);
        let value = aes.get_mut(ch);
        aesthetic_combo(ui, ch.name(), geom.uses(ch), value, &columns, |ui| match ch {
            Channel::Color => {
                let current = k.color.as_deref().unwrap_or(&theme_mark);
                let mut rgb = Rgb::parse(current).map_or([0, 0, 0], |c| [c.0, c.1, c.2]);
                if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                    k.color = Some(Rgb(rgb[0], rgb[1], rgb[2]).hex());
                }
                if k.color.is_some() && ui.small_button("theme").on_hover_text("Use the theme's color").clicked() {
                    k.color = None;
                }
            }
            Channel::Alpha => {
                ui.add(egui::Slider::new(&mut k.alpha, 0.05..=1.0).fixed_decimals(2));
            }
            _ => {
                ui.add(egui::Slider::new(&mut k.size, 0.5..=12.0).suffix(" px").fixed_decimals(1));
            }
        });
    }
}
