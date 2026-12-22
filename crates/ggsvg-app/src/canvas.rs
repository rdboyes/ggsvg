//! The chart preview: click an element to inspect it, drop column pills onto it to map them.

use eframe::egui::{self, Color32, Pos2, Stroke, StrokeKind};
use ggsvg_core::{Channel, Element, Facet, PlotSpec};

use crate::app::App;
use crate::pills::ColumnDrag;

const BOX_SIZE: egui::Vec2 = egui::vec2(116.0, 64.0);
const BOX_GAP: f32 = 12.0;

/// What a dropped column is assigned to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Slot {
    Channel(Channel),
    /// Split the chart into panels by the column (facet_wrap).
    Facet,
}

impl Slot {
    fn name(self) -> &'static str {
        match self {
            Slot::Channel(c) => c.name(),
            Slot::Facet => "facet",
        }
    }

    fn accepts(self, spec: &PlotSpec, numeric: bool) -> bool {
        match self {
            Slot::Channel(c) => spec.accepts(c, numeric),
            Slot::Facet => true,
        }
    }

    /// The column currently in this slot.
    fn current(self, spec: &PlotSpec) -> Option<String> {
        match self {
            Slot::Channel(c) => spec.aes.get(c).map(str::to_owned),
            Slot::Facet => {
                let cols = spec.facet.columns();
                (!cols.is_empty()).then(|| cols.join(" × "))
            }
        }
    }
}

/// Assigns a column to a slot and returns the element to select afterwards.
pub fn assign(spec: &mut PlotSpec, slot: Slot, column: String) -> Element {
    match slot {
        Slot::Channel(c) => {
            *spec.aes.get_mut(c) = Some(column);
            if c == spec.horizontal_channel() {
                Element::XAxis
            } else if c == spec.vertical_channel() {
                Element::YAxis
            } else {
                Element::Panel
            }
        }
        Slot::Facet => {
            let scales = spec.facet.scales();
            spec.facet = match &spec.facet {
                Facet::Grid { cols, .. } => Facet::Grid { rows: Some(column), cols: cols.clone(), scales },
                _ => Facet::Wrap { column, ncol: None, scales },
            };
            Element::Strip
        }
    }
}

/// Somewhere a dragged column can be dropped.
struct Target {
    slot: Slot,
    rect: egui::Rect,
    accepts: bool,
    /// An aesthetic box (drawn as a card) rather than an axis zone.
    is_box: bool,
}

/// Aesthetic slots offered as boxes over the plot: those some layer uses, plus facet.
fn box_slots(spec: &PlotSpec) -> Vec<Slot> {
    Channel::AESTHETICS.into_iter().filter(|&c| spec.uses(c)).map(Slot::Channel).chain([Slot::Facet]).collect()
}

pub fn show(ui: &mut egui::Ui, app: &mut App, fit: f32) {
    if app.df.is_some() && !app.spec.missing().is_empty() {
        required_slots(ui, app, fit);
        return;
    }
    let tex = match (&app.svg, &app.texture) {
        (Ok(_), Some(tex)) => tex.clone(),
        (Err(msg), _) => {
            ui.centered_and_justified(|ui| ui.label(msg.as_str()));
            return;
        }
        _ => return,
    };
    let ctx = ui.ctx().clone();
    let size = egui::vec2(app.spec.width as f32, app.spec.height as f32) * fit;
    let rect = egui::Rect::from_center_size(ui.available_rect_before_wrap().center(), size);
    let response = ui.allocate_rect(rect, egui::Sense::click());
    egui::Image::new(&tex).paint_at(ui, rect);

    let scale = size.x / app.spec.width as f32;
    let to_screen = |r: ggsvg_core::Rect| {
        egui::Rect::from_min_max(
            rect.min + egui::vec2(r.x0 as f32, r.y0 as f32) * scale,
            rect.min + egui::vec2(r.x1 as f32, r.y1 as f32) * scale,
        )
    };
    let pointer = ctx.pointer_hover_pos().filter(|p| rect.contains(*p));
    let hit = pointer.and_then(|p| {
        let q = (p - rect.min) / scale;
        app.layout.hit(q.x as f64, q.y as f64)
    });

    let painter = ui.painter_at(rect.expand(2.0));
    let accent = ui.visuals().selection.stroke.color;
    let panels = app.layout.bounds(Element::Panel).map(to_screen);

    if let Some(drag) = egui::DragAndDrop::payload::<ColumnDrag>(&ctx) {
        let spec = &app.spec;
        let mut targets = Vec::new();
        for (el, ch) in [(Element::XAxis, spec.horizontal_channel()), (Element::YAxis, spec.vertical_channel())] {
            if spec.uses(ch) {
                for r in app.layout.rects(el) {
                    let slot = Slot::Channel(ch);
                    targets.push(Target { slot, rect: to_screen(r), accepts: slot.accepts(spec, drag.numeric), is_box: false });
                }
            }
        }
        for r in app.layout.rects(Element::Strip) {
            targets.push(Target { slot: Slot::Facet, rect: to_screen(r), accepts: true, is_box: false });
        }

        // Aesthetic boxes fade in while the column is over the plot area (or its legend).
        let slots = box_slots(spec);
        let boxes = panels.map(|p| box_rects(p, &slots)).unwrap_or_default();
        let over_boxes = pointer.is_some_and(|p| boxes.iter().any(|(_, r)| r.contains(p)));
        let over_plot = matches!(hit, Some(Element::Panel | Element::Legend)) || over_boxes;
        let t = ctx.animate_bool_with_time(egui::Id::unique("aesthetic-boxes"), over_plot, 0.15);
        if let (Some(panel), true) = (panels, t > 0.0) {
            painter.rect_filled(panel, 0.0, ui.visuals().panel_fill.gamma_multiply(0.75 * t));
            for (slot, r) in boxes {
                targets.push(Target { slot, rect: r, accepts: slot.accepts(spec, drag.numeric), is_box: true });
            }
        }

        let hovered = pointer.and_then(|p| targets.iter().rposition(|t| t.rect.contains(p)));
        for (i, target) in targets.iter().enumerate() {
            let is_hovered = hovered == Some(i);
            if target.is_box {
                let current = target.slot.current(spec).unwrap_or_else(|| "—".into());
                paint_box(ui, &painter, target, is_hovered, t, &current, drag.numeric);
            } else {
                let (fill, stroke) = target_style(ui, target.accepts, is_hovered);
                painter.rect(target.rect, 4.0, fill, stroke, StrokeKind::Inside);
                if is_hovered {
                    painter.text(target.rect.center(), egui::Align2::CENTER_CENTER, target.slot.name(), egui::FontId::proportional(18.0), stroke.color);
                }
            }
        }

        if ctx.input(|i| i.pointer.any_released()) {
            if let Some(target) = hovered.map(|i| &targets[i]).filter(|tg| tg.accepts && (!tg.is_box || t > 0.5)) {
                app.selected = Some(assign(&mut app.spec, target.slot, drag.name.clone()));
            }
            egui::DragAndDrop::clear_payload(&ctx);
        }
    } else {
        if let Some(el) = hit {
            if app.selected != Some(el) {
                for r in app.layout.rects(el) {
                    painter.rect_stroke(to_screen(r), 3.0, Stroke::new(1.0, accent.gamma_multiply(0.5)), StrokeKind::Inside);
                }
            }
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            app.selected = hit;
        }
    }

    if let Some(sel) = app.selected {
        for r in app.layout.rects(sel) {
            painter.rect_stroke(to_screen(r), 3.0, Stroke::new(2.0, accent), StrokeKind::Inside);
        }
    }
}

/// Shown instead of the chart until every layer has its required columns:
/// one drop box per missing channel, always visible.
fn required_slots(ui: &mut egui::Ui, app: &mut App, fit: f32) {
    let ctx = ui.ctx().clone();
    let missing = app.spec.missing();
    let avail = ui.available_rect_before_wrap();
    let want = egui::vec2(app.spec.width as f32, app.spec.height as f32) * fit;
    let rows = missing.len().div_ceil(3).max(1) as f32;
    let need = egui::vec2(BOX_SIZE.x + 60.0, rows * (BOX_SIZE.y + BOX_GAP) + 150.0);
    let size = want.max(need).min(avail.size());
    let rect = egui::Rect::from_center_size(avail.center(), size);
    ui.allocate_rect(rect, egui::Sense::hover());
    let painter = ui.painter_at(rect.expand(2.0));
    let v = ui.visuals();
    painter.rect(rect, 6.0, v.extreme_bg_color, Stroke::new(1.0, v.weak_text_color().gamma_multiply(0.4)), StrokeKind::Inside);

    let mut geoms: Vec<String> =
        app.spec.layers.iter().filter(|l| l.missing(&app.spec.aes).next().is_some()).map(|l| l.geom.name().to_lowercase()).collect();
    geoms.dedup();
    let hint = format!("Drag columns from the bar above to make a {}", geoms.join(" + "));
    let mut job = egui::text::LayoutJob::simple(hint, egui::FontId::proportional(14.0), v.weak_text_color(), rect.width() - 32.0);
    job.halign = egui::Align::Center;
    let galley = painter.layout_job(job);
    // Center the hint and the boxes together as one block.
    let hint_h = galley.size().y + 14.0;
    let slots: Vec<Slot> = missing.iter().map(|&c| Slot::Channel(c)).collect();
    let boxes: Vec<(Slot, egui::Rect)> =
        slot_rects(rect, &slots).into_iter().map(|(c, r)| (c, r.translate(egui::vec2(0.0, hint_h / 2.0)))).collect();
    if let Some(top) = boxes.iter().map(|(_, r)| r.top()).reduce(f32::min) {
        painter.galley(egui::pos2(rect.center().x, top - hint_h), galley, v.weak_text_color());
    }

    let drag = egui::DragAndDrop::payload::<ColumnDrag>(&ctx);
    let targets: Vec<Target> = boxes
        .into_iter()
        .map(|(slot, r)| Target { slot, rect: r, accepts: drag.as_ref().is_none_or(|d| slot.accepts(&app.spec, d.numeric)), is_box: true })
        .collect();
    let pointer = ctx.pointer_hover_pos();
    let hovered = drag.as_ref().and(pointer).and_then(|p| targets.iter().position(|t| t.rect.contains(p)));
    let numeric = drag.as_ref().is_some_and(|d| d.numeric);
    for (i, target) in targets.iter().enumerate() {
        paint_box(ui, &painter, target, hovered == Some(i), 1.0, "drop a column", numeric);
    }

    if let Some(drag) = drag
        && ctx.input(|i| i.pointer.any_released())
    {
        if let Some(target) = hovered.map(|i| &targets[i]).filter(|t| t.accepts) {
            assign(&mut app.spec, target.slot, drag.name.clone());
        }
        egui::DragAndDrop::clear_payload(&ctx);
    }
}

/// Fill and stroke of a drop target, by whether the dragged column fits and whether it is hovered.
fn target_style(ui: &egui::Ui, accepts: bool, hovered: bool) -> (Color32, Stroke) {
    let accent = ui.visuals().selection.stroke.color;
    let accent_fill = ui.visuals().selection.bg_fill;
    match (accepts, hovered) {
        (false, true) => (Color32::from_rgba_unmultiplied(200, 60, 60, 50), Stroke::new(1.5, Color32::from_rgb(200, 60, 60))),
        (false, false) => (Color32::TRANSPARENT, Stroke::new(1.0, Color32::GRAY.gamma_multiply(0.5))),
        (true, true) => (accent_fill.gamma_multiply(0.55), Stroke::new(2.0, accent)),
        (true, false) => (accent_fill.gamma_multiply(0.15), Stroke::new(1.0, accent.gamma_multiply(0.6))),
    }
}

/// A card naming the slot, with `current` (its column, or a hint) underneath, faded by `alpha`.
fn paint_box(ui: &egui::Ui, painter: &egui::Painter, target: &Target, hovered: bool, alpha: f32, current: &str, dragged_numeric: bool) {
    let (fill, stroke) = target_style(ui, target.accepts, hovered);
    let card = ui.visuals().widgets.inactive.bg_fill;
    let r = target.rect;
    painter.rect(r, 8.0, card.gamma_multiply(alpha), Stroke::new(stroke.width, stroke.color.gamma_multiply(alpha)), StrokeKind::Inside);
    painter.rect_filled(r, 8.0, fill.gamma_multiply(alpha));
    let text = if target.accepts { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
    let sub = match (target.accepts, dragged_numeric) {
        (true, _) => current,
        (false, true) => "text only",
        (false, false) => "numeric only",
    };
    let k = (r.height() / BOX_SIZE.y).clamp(0.6, 1.0);
    let c = r.center();
    painter.text(c - egui::vec2(0.0, 9.0 * k), egui::Align2::CENTER_CENTER, target.slot.name(), egui::FontId::proportional(16.0 * k), text.gamma_multiply(alpha));
    painter.text(c + egui::vec2(0.0, 12.0 * k), egui::Align2::CENTER_CENTER, sub, egui::FontId::proportional(11.0 * k), text.gamma_multiply(0.7 * alpha));
}

/// Full-size boxes for required slots: centered rows of up to three, wrapping as needed.
fn slot_rects(area: egui::Rect, slots: &[Slot]) -> Vec<(Slot, egui::Rect)> {
    let per_row = (((area.width() - 24.0 + BOX_GAP) / (BOX_SIZE.x + BOX_GAP)).floor() as usize).clamp(1, 3);
    grid_rects(area, slots, per_row, 1.0)
}

/// Boxes in a centered grid: `per_row` per row, scaled by `k`.
fn grid_rects(area: egui::Rect, slots: &[Slot], per_row: usize, k: f32) -> Vec<(Slot, egui::Rect)> {
    let per_row = per_row.max(1);
    let (w, gap) = (BOX_SIZE * k, BOX_GAP * k);
    let rows = slots.len().div_ceil(per_row);
    let total_h = rows as f32 * w.y + rows.saturating_sub(1) as f32 * gap;
    let top = area.center().y - total_h / 2.0;
    slots
        .chunks(per_row)
        .enumerate()
        .flat_map(|(row, chunk)| {
            let n = chunk.len() as f32;
            let left = area.center().x - (n * w.x + (n - 1.0) * gap) / 2.0;
            chunk.iter().enumerate().map(move |(i, &s)| {
                (s, egui::Rect::from_min_size(Pos2::new(left + i as f32 * (w.x + gap), top + row as f32 * (w.y + gap)), w))
            })
        })
        .collect()
}

/// Aesthetic boxes over the plot: as large as fits (up to full size), in as few rows as possible.
fn box_rects(area: egui::Rect, slots: &[Slot]) -> Vec<(Slot, egui::Rect)> {
    let n = slots.len().max(1);
    let (aw, ah) = (area.width() * 0.94, area.height() * 0.94);
    let mut best = (0.0f32, n);
    for per_row in 1..=n {
        let rows = n.div_ceil(per_row) as f32;
        let wk = aw / (per_row as f32 * BOX_SIZE.x + (per_row as f32 - 1.0) * BOX_GAP);
        let hk = ah / (rows * BOX_SIZE.y + (rows - 1.0) * BOX_GAP);
        let k = wk.min(hk).min(1.0);
        if k > best.0 + 1e-3 {
            best = (k, per_row);
        }
    }
    grid_rects(area, slots, best.1, best.0.max(0.3))
}
