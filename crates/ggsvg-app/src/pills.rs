//! The row of column "pills" above the chart. Pills are dragged onto the chart to map columns.

use eframe::egui;
use ggsvg_core::{Channel, Facet};

use crate::app::App;
use crate::canvas::{Slot, assign};

/// Drag-and-drop payload: a column being dragged from the pill bar.
#[derive(Debug, Clone)]
pub struct ColumnDrag {
    pub name: String,
    pub numeric: bool,
}

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let Some(df) = &app.df else {
        ui.weak("Open a CSV file to see its columns here.");
        return;
    };
    let spec = &app.spec;
    let columns: Vec<(String, bool)> = df.columns.iter().map(|c| (c.name.clone(), c.is_numeric())).collect();
    let mut assigns: Vec<(Slot, String)> = Vec::new();
    let mut unassign: Option<String> = None;

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for (name, numeric) in columns {
            let mut roles: Vec<&str> = Channel::ALL
                .into_iter()
                .filter(|&c| spec.uses(c) && spec.aes.get(c) == Some(name.as_str()))
                .map(|c| c.name())
                .collect();
            if spec.facet.columns().contains(&name.as_str()) {
                roles.push("facet");
            }
            let id = egui::Id::unique(("pill", &name));
            let payload = ColumnDrag { name: name.clone(), numeric };
            let rect = ui.dnd_drag_source(id, payload, |ui| pill(ui, &name, numeric, &roles)).response.rect;

            // Right-click menu, for assigning without dragging.
            let menu = ui.interact(rect, id.with("menu"), egui::Sense::click());
            menu.on_hover_text_at_pointer("Drag onto the chart, or right-click").context_menu(|ui| {
                for ch in Channel::ALL.into_iter().filter(|&c| spec.accepts(c, numeric)) {
                    if ui.button(format!("Use as {}", ch.name())).clicked() {
                        assigns.push((Slot::Channel(ch), name.clone()));
                    }
                }
                if ui.button("Facet by").clicked() {
                    assigns.push((Slot::Facet, name.clone()));
                }
                if !roles.is_empty() {
                    ui.separator();
                    if ui.button("Unassign").clicked() {
                        unassign = Some(name.clone());
                    }
                }
            });
        }
    });

    for (slot, name) in assigns {
        app.selected = Some(assign(&mut app.spec, slot, name));
    }
    if let Some(name) = unassign {
        for ch in Channel::ALL {
            if app.spec.aes.get(ch) == Some(name.as_str()) {
                *app.spec.aes.get_mut(ch) = None;
            }
        }
        app.spec.facet = match std::mem::take(&mut app.spec.facet) {
            Facet::Wrap { column, .. } if column == name => Facet::None,
            Facet::Grid { rows, cols, scales } => {
                let keep = |c: Option<String>| c.filter(|c| *c != name);
                match (keep(rows), keep(cols)) {
                    (None, None) => Facet::None,
                    (rows, cols) => Facet::Grid { rows, cols, scales },
                }
            }
            other => other,
        };
    }
}

/// A rounded label: grey when the column is unassigned, highlighted with role badges when it is mapped.
fn pill(ui: &mut egui::Ui, name: &str, numeric: bool, roles: &[&str]) {
    let v = ui.visuals();
    let assigned = !roles.is_empty();
    let (fill, fg) = if assigned {
        (v.selection.bg_fill, v.selection.stroke.color)
    } else {
        (v.widgets.inactive.bg_fill, v.widgets.inactive.fg_stroke.color)
    };
    let badge_fill = fg.gamma_multiply(0.25);
    egui::Frame::new()
        .fill(fill)
        .corner_radius(11.0)
        .inner_margin(egui::Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let glyph = if numeric { "#" } else { "Aa" };
                let tip = if numeric { "numeric" } else { "text" };
                ui.add(egui::Label::new(egui::RichText::new(glyph).small().color(fg.gamma_multiply(0.7))).selectable(false))
                    .on_hover_text(tip);
                ui.add(egui::Label::new(egui::RichText::new(name).color(fg)).selectable(false));
                for r in roles {
                    egui::Frame::new()
                        .fill(badge_fill)
                        .corner_radius(6.0)
                        .inner_margin(egui::Margin::symmetric(5, 0))
                        .show(ui, |ui| {
                            ui.add(egui::Label::new(egui::RichText::new(*r).small().strong().color(fg)).selectable(false));
                        });
                }
            });
        });
}
