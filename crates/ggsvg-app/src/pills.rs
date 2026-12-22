//! The row of column "pills" above the chart. Pills are dragged onto the chart to map columns.

use eframe::egui;
use ggsvg_core::Channel;

use crate::app::App;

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
    let geom = app.spec.geom;
    let columns: Vec<(String, bool)> = df.columns.iter().map(|c| (c.name.clone(), c.is_numeric())).collect();
    let mut changes: Vec<(Channel, Option<String>)> = Vec::new();

    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        for (name, numeric) in columns {
            let roles: Vec<Channel> = Channel::ALL
                .into_iter()
                .filter(|&c| geom.uses(c) && app.spec.aes.get(c) == Some(name.as_str()))
                .collect();
            let id = egui::Id::unique(("pill", &name));
            let payload = ColumnDrag { name: name.clone(), numeric };
            let rect = ui.dnd_drag_source(id, payload, |ui| pill(ui, &name, numeric, &roles)).response.rect;

            // Right-click menu, for assigning without dragging.
            let menu = ui.interact(rect, id.with("menu"), egui::Sense::click());
            menu.on_hover_text_at_pointer("Drag onto the chart, or right-click").context_menu(|ui| {
                for ch in Channel::ALL.into_iter().filter(|&c| geom.accepts(c, numeric)) {
                    if ui.button(format!("Use as {}", ch.name())).clicked() {
                        changes.push((ch, Some(name.clone())));
                    }
                }
                if !roles.is_empty() {
                    ui.separator();
                    if ui.button("Unassign").clicked() {
                        changes.extend(roles.iter().map(|&r| (r, None)));
                    }
                }
            });
        }
    });

    for (ch, value) in changes {
        *app.spec.aes.get_mut(ch) = value;
    }
}

/// A rounded label: grey when the column is unassigned, highlighted with role badges when it is mapped.
fn pill(ui: &mut egui::Ui, name: &str, numeric: bool, roles: &[Channel]) {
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
                            ui.add(egui::Label::new(egui::RichText::new(r.name()).small().strong().color(fg)).selectable(false));
                        });
                }
            });
        });
}
