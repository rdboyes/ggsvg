//! The chart preview: click an element to inspect it, drop column pills onto it to map them.

use eframe::egui::{self, Color32, Pos2, Stroke, StrokeKind};
use ggsvg_core::{Channel, Element, Facet, PlotSpec};

use crate::app::App;
use crate::pills::ColumnDrag;
use crate::{geom_picker, inspector, style, words};

const BOX_SIZE: egui::Vec2 = egui::vec2(128.0, 64.0);
const BOX_GAP: f32 = 12.0;

/// What a dropped column is assigned to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Slot {
    Channel(Channel),
    /// Split the chart into panels by the column (facet_wrap).
    Facet,
}

impl Slot {
    pub fn label(self) -> &'static str {
        match self {
            Slot::Channel(c) => words::channel(c).0,
            Slot::Facet => "Panels",
        }
    }

    pub fn tip(self) -> &'static str {
        match self {
            Slot::Channel(c) => words::channel(c).1,
            Slot::Facet => "A small chart for each value. ggplot2: facet_wrap",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Slot::Channel(c) => words::badge(c),
            Slot::Facet => "Panels",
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

/// Undoes [`assign`]: takes `column` out of one slot, leaving its other uses alone.
pub fn clear(spec: &mut PlotSpec, slot: Slot, column: &str) {
    match slot {
        Slot::Channel(c) => {
            let current = spec.aes.get_mut(c);
            if current.as_deref() == Some(column) {
                *current = None;
            }
        }
        Slot::Facet => {
            spec.facet = match std::mem::take(&mut spec.facet) {
                Facet::Wrap { column: c, .. } if c == column => Facet::None,
                Facet::Grid { rows, cols, scales } => {
                    let keep = |c: Option<String>| c.filter(|c| c != column);
                    match (keep(rows), keep(cols)) {
                        (None, None) => Facet::None,
                        (rows, cols) => Facet::Grid { rows, cols, scales },
                    }
                }
                other => other,
            }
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
    let tex = match (&app.svg, &app.texture) {
        (Ok(_), Some(tex)) if app.spec.missing().is_empty() => tex.clone(),
        _ => {
            setup(ui, app);
            return;
        }
    };
    // Clicking beside the chart deselects.
    if ui.interact(ui.available_rect_before_wrap(), ui.scope_id().with("workspace"), egui::Sense::click()).clicked() {
        app.selected = None;
    }
    let ctx = ui.ctx().clone();
    let size = egui::vec2(app.spec.width as f32, app.spec.height as f32) * fit;
    let rect = egui::Rect::from_center_size(ui.available_rect_before_wrap().center(), size);
    app.chart_rect = rect;
    let response = ui.allocate_rect(rect, egui::Sense::click());
    let shadow = egui::Shadow { offset: [0, 6], blur: 28, spread: 0, color: Color32::from_black_alpha(150) };
    ui.painter().add(shadow.as_shape(rect, 0.0));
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
    let accent = style::ACCENT;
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
            painter.rect_filled(panel, 0.0, style::WORKSPACE.gamma_multiply(0.75 * t));
            for (slot, r) in boxes {
                targets.push(Target { slot, rect: r, accepts: slot.accepts(spec, drag.numeric), is_box: true });
            }
        }

        let hovered = pointer.and_then(|p| targets.iter().rposition(|t| t.rect.contains(p)));
        for (i, target) in targets.iter().enumerate() {
            let is_hovered = hovered == Some(i);
            if target.is_box {
                let current = target.slot.current(spec).unwrap_or_else(|| "Drop here".into());
                paint_box(&painter, target, is_hovered, t, &current, drag.numeric);
            } else {
                let (fill, stroke) = target_style(target.accepts, is_hovered);
                painter.rect(target.rect, 4.0, fill, stroke, StrokeKind::Inside);
                if is_hovered {
                    painter.text(target.rect.center(), egui::Align2::CENTER_CENTER, target.slot.label(), style::semibold_font(16.0), Color32::WHITE);
                }
            }
        }

        if ctx.input(|i| i.pointer.any_released()) {
            if let Some(target) = hovered.map(|i| &targets[i]).filter(|tg| tg.accepts && (!tg.is_box || t > 0.5)) {
                let element = assign(&mut app.spec, target.slot, drag.name.clone());
                app.select(element);
            }
            egui::DragAndDrop::clear_payload(&ctx);
        }
    } else {
        // Popups and windows over the chart cover it.
        let hit = hit.filter(|_| response.hovered());
        if let Some(el) = hit {
            if app.selected != Some(el) {
                for r in app.layout.rects(el) {
                    painter.rect_stroke(to_screen(r), 3.0, Stroke::new(1.0, accent.gamma_multiply(0.5)), StrokeKind::Inside);
                }
            }
            ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if response.clicked() {
            match hit {
                Some(el) => app.select(el),
                None => app.selected = None,
            }
        }
    }

    if let Some(sel) = app.selected {
        for r in app.layout.rects(sel) {
            painter.rect_stroke(to_screen(r), 3.0, Stroke::new(2.0, accent), StrokeKind::Inside);
        }
    }
    if let (Some(el), Some(p), false) = (hit, pointer, egui::DragAndDrop::has_any_payload(&ctx))
        && response.hovered()
        && app.selected != Some(el)
    {
        hover_label(ui, rect, p, &format!("Edit {}", words::element(el, &app.spec).to_lowercase()));
    }
}

/// Says what a click would edit, beside the pointer.
fn hover_label(ui: &egui::Ui, chart: egui::Rect, pointer: Pos2, text: &str) {
    let painter = ui.painter();
    let galley = painter.layout_no_wrap(text.to_owned(), egui::FontId::proportional(12.0), Color32::WHITE);
    let size = galley.size() + egui::vec2(16.0, 8.0);
    let mut min = pointer + egui::vec2(14.0, 18.0);
    min.x = min.x.min(chart.right() - size.x).max(chart.left());
    min.y = min.y.min(chart.bottom() - size.y);
    painter.rect_filled(egui::Rect::from_min_size(min, size), 5.0, Color32::from_black_alpha(215));
    painter.galley(min + egui::vec2(8.0, 4.0), galley, Color32::WHITE);
}

/// Shown instead of the chart until it can be drawn: pictures of chart types, and a box for each
/// column the layers need. Says what is wrong if the columns are there but can't be drawn.
fn setup(ui: &mut egui::Ui, app: &mut App) {
    let ctx = ui.ctx().clone();
    let area = ui.available_rect_before_wrap();
    let mut slots: Vec<Slot> = Vec::new();
    for &c in app.spec.layers.iter().flat_map(|l| l.geom.required()) {
        if !slots.contains(&Slot::Channel(c)) {
            slots.push(Slot::Channel(c));
        }
    }
    let error = app.svg.as_ref().err().filter(|_| app.spec.missing().is_empty()).map(|e| words::capitalize(e));
    app.layer = app.layer.min(app.spec.layers.len().saturating_sub(1));

    let width = (4.0 * 88.0 + 3.0 * 6.0f32).min(area.width() - 34.0);
    let per_row = if slots.len() == 4 { 2 } else { 3 }.min(((width + BOX_GAP) / (BOX_SIZE.x + BOX_GAP)) as usize).max(1);
    let mut boxes_area = egui::Rect::NOTHING;
    let height_id = ui.scope_id().with("setup-height");
    let height = ui.data(|d| d.get_temp::<f32>(height_id)).unwrap_or(420.0);
    let top = (area.center().y - height / 2.0).max(area.top());
    let rect = egui::Rect::from_min_max(egui::pos2(area.center().x - width / 2.0 - 17.0, top), egui::pos2(area.center().x + width / 2.0 + 17.0, area.bottom()));
    let card = ui.scope_builder(egui::UiBuilder::new().max_rect(rect), |ui| {
        egui::ScrollArea::vertical().show(ui, |ui| {
            style::card().show(ui, |ui| {
                ui.set_width(width);
                if let Some(e) = &error {
                    ui.label(style::bold("This chart can't be drawn").size(15.0).color(style::ERROR));
                    ui.label(e);
                    ui.weak("Try another chart type or column.");
                    ui.add_space(8.0);
                }
                ui.heading("1. Pick a chart type");
                chart_types(ui, app);
                ui.add_space(10.0);
                ui.heading(if slots.is_empty() { "2. Add a layer that uses your data" } else { "2. Add your columns" });
                if slots.is_empty() {
                    ui.weak("A reference line needs something to go with it. Use \u{201c}+ Add\u{201d} under Layers.");
                } else {
                    ui.weak("Drag them from the Columns list, or click a box to choose.");
                    let rows = slots.len().div_ceil(per_row) as f32;
                    let size = egui::vec2(width, rows * (BOX_SIZE.y + BOX_GAP) - BOX_GAP);
                    boxes_area = ui.allocate_exact_size(size, egui::Sense::hover()).0;
                    drop_boxes(ui, app, grid_rects(boxes_area, &slots, per_row, 1.0));
                }
            })
            .response
            .rect
        })
        .inner
    });
    let used = card.inner.height();
    if (used - height).abs() > 0.5 {
        ui.data_mut(|d| d.insert_temp(height_id, used));
        ctx.request_repaint();
    }
}

fn chart_types(ui: &mut egui::Ui, app: &mut App) {
    let current = app.spec.layers.get(app.layer).map(|l| l.geom);
    let mut picked = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(6.0, 6.0);
        let mut shown = geom_picker::COMMON.to_vec();
        // Always show the current type, even if it came from "More".
        shown.extend(current.filter(|g| !geom_picker::COMMON.contains(g)));
        for g in shown {
            if geom_picker::tile(ui, g, current == Some(g)).clicked() {
                picked = Some(g);
            }
        }
        let more = ui.add(egui::Button::new("More…").min_size(egui::vec2(88.0, 66.0)));
        picked = geom_picker::popup(&more, current).or(picked);
    });
    if let (Some(g), Some(l)) = (picked, app.spec.layers.get_mut(app.layer)) {
        inspector::set_geom(l, g);
    }
}

/// Boxes that take a column by drag or from a menu.
fn drop_boxes(ui: &mut egui::Ui, app: &mut App, boxes: Vec<(Slot, egui::Rect)>) {
    let ctx = ui.ctx().clone();
    let drag = egui::DragAndDrop::payload::<ColumnDrag>(&ctx);
    let columns: Vec<(String, bool)> = app.df.iter().flat_map(|df| &df.columns).map(|c| (c.name.clone(), c.is_numeric())).collect();
    let mut chosen = None;
    for (slot, rect) in boxes {
        let r = ui.interact(rect, ui.scope_id().with(("slot", slot.label())), egui::Sense::click());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Choose {}", slot.label())));
        let hovered = r.hovered() || (drag.is_some() && ctx.pointer_hover_pos().is_some_and(|p| rect.contains(p)));
        let target = Target { slot, rect, accepts: drag.as_ref().is_none_or(|d| slot.accepts(&app.spec, d.numeric)), is_box: true };
        let current = slot.current(&app.spec).unwrap_or_else(|| "Choose a column".into());
        paint_box(ui.painter(), &target, hovered, 1.0, &current, drag.as_ref().is_some_and(|d| d.numeric));
        if let Some(d) = &drag
            && hovered
            && target.accepts
            && ctx.input(|i| i.pointer.any_released())
        {
            chosen = Some((slot, d.name.clone()));
        }
        egui::Popup::menu(&r).gap(4.0).show(|ui| {
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                let mut any = false;
                for (name, numeric) in columns.iter().filter(|(_, n)| slot.accepts(&app.spec, *n)) {
                    any = true;
                    let text = egui::RichText::new(name).color(style::column_color(*numeric));
                    if ui.selectable_label(slot.current(&app.spec).as_deref() == Some(name), text).clicked() {
                        chosen = Some((slot, name.clone()));
                    }
                }
                if !any {
                    ui.weak("No column in this file fits here.");
                }
            });
        });
        r.on_hover_text(slot.tip());
    }
    if let Some((slot, name)) = chosen {
        assign(&mut app.spec, slot, name);
    }
    if drag.is_some() && ctx.input(|i| i.pointer.any_released()) {
        egui::DragAndDrop::clear_payload(&ctx);
    }
}

/// Shown before any file is open. Returns true if the user asked to open one.
pub fn start(ui: &mut egui::Ui) -> bool {
    let area = ui.available_rect_before_wrap();
    let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
    let size = egui::vec2(480.0, 252.0).min(area.size());
    let rect = egui::Rect::from_center_size(area.center(), size);
    let color = if hovering { style::ACCENT } else { style::BORDER };
    ui.painter().rect_filled(rect, 14.0, if hovering { style::ACCENT_BG.gamma_multiply(0.5) } else { style::PANEL });
    ui.painter().rect_stroke(rect, 14.0, Stroke::new(if hovering { 2.0 } else { 1.0 }, color), StrokeKind::Inside);
    let mut open = false;
    ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(24.0)).layout(egui::Layout::top_down(egui::Align::Center)), |ui| {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let icons = [ggsvg_core::Geom::Point, ggsvg_core::Geom::Smooth, ggsvg_core::Geom::Col, ggsvg_core::Geom::Density];
            ui.add_space((ui.available_width() - icons.len() as f32 * 60.0 + 20.0) / 2.0);
            ui.spacing_mut().item_spacing.x = 20.0;
            for g in icons {
                let (r, _) = ui.allocate_exact_size(egui::vec2(40.0, 34.0), egui::Sense::hover());
                geom_picker::icon(ui.painter(), r, g, style::ACCENT);
            }
        });
        ui.add_space(18.0);
        ui.label(style::bold("Make a chart from a CSV file").size(20.0));
        ui.weak(if hovering { "Drop it to open" } else { "Drop a file here, or choose one from your computer" });
        ui.add_space(14.0);
        open = ui.add(style::primary_button("Open CSV…").min_size(egui::vec2(130.0, 34.0))).clicked();
        ui.add_space(4.0);
        ui.label(egui::RichText::new("Ctrl+O").small().color(style::WEAK));
    });
    open
}

/// Fill and stroke of a drop target, by whether the dragged column fits and whether it is hovered.
fn target_style(accepts: bool, hovered: bool) -> (Color32, Stroke) {
    match (accepts, hovered) {
        (false, true) => (style::ERROR.gamma_multiply(0.2), Stroke::new(1.5, style::ERROR)),
        (false, false) => (Color32::TRANSPARENT, Stroke::new(1.0, style::BORDER)),
        (true, true) => (style::ACCENT.gamma_multiply(0.45), Stroke::new(2.0, style::ACCENT)),
        (true, false) => (style::ACCENT.gamma_multiply(0.1), Stroke::new(1.0, style::ACCENT.gamma_multiply(0.6))),
    }
}

/// A card naming the slot, with `current` (its column, or a hint) underneath, faded by `alpha`.
fn paint_box(painter: &egui::Painter, target: &Target, hovered: bool, alpha: f32, current: &str, dragged_numeric: bool) {
    let (fill, stroke) = target_style(target.accepts, hovered);
    let r = target.rect;
    painter.rect(r, 8.0, style::RAISED.gamma_multiply(alpha), Stroke::new(stroke.width, stroke.color.gamma_multiply(alpha)), StrokeKind::Inside);
    painter.rect_filled(r, 8.0, fill.gamma_multiply(alpha));
    let (text, weak) = if target.accepts { (Color32::WHITE, style::TEXT) } else { (style::WEAK, style::WEAK) };
    let sub = match (target.accepts, dragged_numeric) {
        (true, _) => current,
        (false, true) => "Text only",
        (false, false) => "Numbers only",
    };
    let k = (r.height() / BOX_SIZE.y).clamp(0.6, 1.0);
    let c = r.center();
    painter.text(c - egui::vec2(0.0, 9.0 * k), egui::Align2::CENTER_CENTER, target.slot.label(), style::semibold_font(14.0 * k), text.gamma_multiply(alpha));
    let mut job = egui::text::LayoutJob::simple_singleline(sub.to_owned(), egui::FontId::proportional(11.5 * k), weak.gamma_multiply(alpha));
    job.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 12.0);
    let galley = painter.layout_job(job);
    painter.galley(c + egui::vec2(-galley.size().x / 2.0, 12.0 * k - galley.size().y / 2.0), galley, weak);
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

#[cfg(test)]
mod tests {
    use super::*;
    use ggsvg_core::FacetScales;

    #[test]
    fn clearing_a_slot_leaves_the_columns_other_uses() {
        let mut spec = PlotSpec::default();
        assign(&mut spec, Slot::Channel(Channel::X), "a".into());
        assign(&mut spec, Slot::Channel(Channel::Color), "a".into());
        assign(&mut spec, Slot::Facet, "a".into());
        clear(&mut spec, Slot::Channel(Channel::Color), "a");
        assert_eq!(spec.aes.get(Channel::Color), None);
        assert_eq!(spec.aes.get(Channel::X), Some("a"));
        assert_eq!(spec.facet.columns(), ["a"]);
        clear(&mut spec, Slot::Facet, "a");
        assert_eq!(spec.facet, Facet::None);
    }

    #[test]
    fn clearing_a_facet_grid_keeps_the_other_side() {
        let grid = |rows: Option<&str>| Facet::Grid { rows: rows.map(Into::into), cols: Some("b".into()), scales: FacetScales::Fixed };
        let mut spec = PlotSpec { facet: grid(Some("a")), ..PlotSpec::default() };
        clear(&mut spec, Slot::Facet, "a");
        assert_eq!(spec.facet, grid(None));
        clear(&mut spec, Slot::Facet, "b");
        assert_eq!(spec.facet, Facet::None);
    }
}
