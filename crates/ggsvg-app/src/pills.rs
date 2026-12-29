//! The list of columns. Columns are dragged onto the chart, or clicked, to use them.

use eframe::egui::{self, Color32, Sense, Stroke, StrokeKind};
use ggsvg_core::{Channel, PlotSpec};

use crate::app::App;
use crate::canvas::{Slot, assign, clear};
use crate::style;

/// Drag-and-drop payload: a column being dragged from the list.
#[derive(Debug, Clone)]
pub struct ColumnDrag {
    pub name: String,
    pub numeric: bool,
}

fn glyph(numeric: bool) -> &'static str {
    if numeric { "#" } else { "Aa" }
}

/// Where `column` is used on the chart.
fn roles(spec: &PlotSpec, column: &str) -> Vec<Slot> {
    let mut roles: Vec<Slot> =
        Channel::ALL.into_iter().filter(|&c| spec.uses(c) && spec.aes.get(c) == Some(column)).map(Slot::Channel).collect();
    if spec.facet.columns().contains(&column) {
        roles.push(Slot::Facet);
    }
    roles
}

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let Some(df) = &app.df else { return };
    let columns: Vec<(String, bool)> = df.columns.iter().map(|c| (c.name.clone(), c.is_numeric())).collect();
    ui.horizontal(|ui| {
        ui.heading("Columns");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(egui::Button::new("View data").selected(app.show_data)).clicked() {
                app.show_data = !app.show_data;
            }
        });
    });
    if roles_empty(app, &columns) {
        ui.weak("Drag one onto the chart, or click it to choose where it goes.");
    }
    // Leave room for the layer list below.
    let max = (ui.available_height() * 0.6).max(120.0);
    egui::ScrollArea::vertical().id_salt("columns").max_height(max).auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for (name, numeric) in columns {
            row(ui, app, name, numeric);
        }
    });
}

fn roles_empty(app: &App, columns: &[(String, bool)]) -> bool {
    columns.iter().all(|(name, _)| roles(&app.spec, name).is_empty())
}

fn row(ui: &mut egui::Ui, app: &mut App, name: String, numeric: bool) {
    let roles = roles(&app.spec, &name);
    let color = style::column_color(numeric);
    let mut remove = None;

    // Reserve a background, lay the row out over it, then size the background to fit.
    let background = ui.painter().add(egui::Shape::Noop);
    let id = ui.scope_id().with(("column", &name));
    let width = ui.available_width();
    // The row reacts below its badges, so it is registered first, with last frame's size.
    let height = ui.data(|d| d.get_temp::<f32>(id)).unwrap_or(32.0);
    let rect = egui::Rect::from_min_size(ui.cursor().min, egui::vec2(width, height));
    let r = ui.interact(rect, id, Sense::click_and_drag());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Column: {name}")));

    let frame = egui::Frame::new().inner_margin(egui::Margin::symmetric(9, 6)).show(ui, |ui| {
        ui.set_width(width - 18.0);
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 5.0);
        ui.horizontal(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(18.0, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_min_width(18.0);
                ui.label(style::bold(glyph(numeric)).size(12.0).color(color));
            });
            ui.add(egui::Label::new(&name).truncate());
        });
        if !roles.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                for &slot in &roles {
                    if badge(ui, slot.badge(), color).clicked() {
                        remove = Some(slot);
                    }
                }
            });
        }
    });
    let rect = frame.response.rect;
    ui.data_mut(|d| d.insert_temp(id, rect.height()));
    let fill = if r.hovered() || r.dragged() { style::RAISED_HOVER } else { style::RAISED };
    ui.painter().set(background, egui::epaint::RectShape::filled(rect, 6.0, fill));

    r.dnd_set_drag_payload(ColumnDrag { name: name.clone(), numeric });
    if r.dragged() {
        ghost(ui.ctx(), &name, numeric);
    }
    let open = (r.clicked() || r.secondary_clicked()).then_some(egui::SetOpenCommand::Toggle);
    let mut pick = None;
    egui::Popup::menu(&r).open_memory(open).gap(2.0).show(|ui| {
        ui.weak("Use for");
        let channels = Channel::ALL.into_iter().filter(|&c| app.spec.accepts(c, numeric)).map(Slot::Channel);
        for slot in channels.chain([Slot::Facet]) {
            let used = roles.contains(&slot);
            if ui.selectable_label(used, slot.label()).on_hover_text(slot.tip()).clicked() {
                pick = Some((slot, used));
            }
        }
    });
    r.on_hover_text(if numeric { "Numbers. Drag onto the chart, or click." } else { "Text. Drag onto the chart, or click." });

    match pick {
        Some((slot, true)) => remove = Some(slot),
        Some((slot, false)) => {
            let element = assign(&mut app.spec, slot, name.clone());
            app.select(element);
        }
        None => {}
    }
    if let Some(slot) = remove {
        clear(&mut app.spec, slot, &name);
    }
}

/// A role with an ×. Clicking it removes the role.
fn badge(ui: &mut egui::Ui, text: &str, color: Color32) -> egui::Response {
    let button = egui::Button::new(egui::RichText::new(format!("{text}  ×")).size(11.0).color(color))
        .fill(color.gamma_multiply(0.16))
        .stroke(Stroke::NONE)
        .corner_radius(9.0)
        .min_size(egui::vec2(0.0, 18.0));
    ui.scope(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(7.0, 1.0);
        ui.spacing_mut().interact_size.y = 18.0;
        ui.add(button)
    })
    .inner
    .on_hover_text(format!("Stop using this column for {text}"))
}

/// The column's name following the pointer while it is dragged.
fn ghost(ctx: &egui::Context, name: &str, numeric: bool) {
    let Some(pos) = ctx.pointer_interact_pos() else { return };
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("column-ghost")));
    let color = style::column_color(numeric);
    let galley = painter.layout_no_wrap(format!("{}  {name}", glyph(numeric)), style::semibold_font(13.0), color);
    let rect = egui::Rect::from_min_size(pos + egui::vec2(16.0, 14.0), galley.size() + egui::vec2(20.0, 10.0));
    painter.rect(rect, 8.0, style::RAISED, Stroke::new(1.0, color), StrokeKind::Inside);
    painter.galley(rect.min + egui::vec2(10.0, 5.0), galley, color);
}
