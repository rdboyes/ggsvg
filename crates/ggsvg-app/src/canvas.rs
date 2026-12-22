//! The chart preview: click an element to inspect it, drop column pills onto it to map them.

use eframe::egui::{self, Color32, Pos2, Stroke, StrokeKind};
use ggsvg_core::{Channel, Element};

use crate::app::App;
use crate::pills::ColumnDrag;

const BOX_SIZE: egui::Vec2 = egui::vec2(116.0, 64.0);
const BOX_GAP: f32 = 12.0;

/// The element a dropped column on this channel belongs to, for selecting it afterwards.
fn element_for(channel: Channel) -> Element {
    match channel {
        Channel::X => Element::XAxis,
        Channel::Y => Element::YAxis,
        _ => Element::Panel,
    }
}

/// Somewhere a dragged column can be dropped.
struct Target {
    channel: Channel,
    rect: egui::Rect,
    accepts: bool,
    /// An aesthetic box (drawn as a card) rather than an axis zone.
    is_box: bool,
}

pub fn show(ui: &mut egui::Ui, app: &mut App, fit: f32) {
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
    let accent_fill = ui.visuals().selection.bg_fill;
    let geom = app.spec.geom;

    if let Some(drag) = egui::DragAndDrop::payload::<ColumnDrag>(&ctx) {
        let mut targets = Vec::new();
        for (ch, el) in [(Channel::X, Element::XAxis), (Channel::Y, Element::YAxis)] {
            if geom.uses(ch) {
                for r in app.layout.rects(el) {
                    targets.push(Target { channel: ch, rect: to_screen(r), accepts: geom.accepts(ch, drag.numeric), is_box: false });
                }
            }
        }

        // Aesthetic boxes fade in while the column is over the plot area (or its legend).
        let over_plot = matches!(hit, Some(Element::Panel | Element::Legend))
            || (pointer.is_some() && aesthetic_boxes_contain(&app.layout, &to_screen, geom, pointer.unwrap()));
        let t = ctx.animate_bool_with_time(egui::Id::unique("aesthetic-boxes"), over_plot, 0.15);
        let panel = app.layout.rects(Element::Panel).next().map(&to_screen);
        if let (Some(panel), true) = (panel, t > 0.0) {
            painter.rect_filled(panel, 0.0, ui.visuals().panel_fill.gamma_multiply(0.75 * t));
            for (ch, r) in box_rects(panel, geom) {
                targets.push(Target { channel: ch, rect: r, accepts: geom.accepts(ch, drag.numeric), is_box: true });
            }
        }

        let hovered = pointer.and_then(|p| targets.iter().rev().position(|t| t.rect.contains(p)).map(|i| targets.len() - 1 - i));
        for (i, target) in targets.iter().enumerate() {
            let is_hovered = hovered == Some(i);
            let (fill, stroke) = match (target.accepts, is_hovered) {
                (false, true) => (Color32::from_rgba_unmultiplied(200, 60, 60, 50), Stroke::new(1.5, Color32::from_rgb(200, 60, 60))),
                (false, false) => (Color32::TRANSPARENT, Stroke::new(1.0, Color32::GRAY.gamma_multiply(0.5))),
                (true, true) => (accent_fill.gamma_multiply(0.55), Stroke::new(2.0, accent)),
                (true, false) => (accent_fill.gamma_multiply(0.15), Stroke::new(1.0, accent.gamma_multiply(0.6))),
            };
            if target.is_box {
                let a = t;
                let card = ui.visuals().widgets.inactive.bg_fill;
                painter.rect(target.rect, 8.0, card.gamma_multiply(a), Stroke::new(stroke.width, stroke.color.gamma_multiply(a)), StrokeKind::Inside);
                painter.rect_filled(target.rect, 8.0, fill.gamma_multiply(a));
                let text = if target.accepts { ui.visuals().text_color() } else { ui.visuals().weak_text_color() };
                let c = target.rect.center();
                painter.text(c - egui::vec2(0.0, 9.0), egui::Align2::CENTER_CENTER, target.channel.name(), egui::FontId::proportional(16.0), text.gamma_multiply(a));
                let current = app.spec.aes.get(target.channel).unwrap_or(if target.accepts { "—" } else { "numeric only" });
                let sub = if !target.accepts && target.channel == Channel::Color { "text only" } else { current };
                painter.text(c + egui::vec2(0.0, 12.0), egui::Align2::CENTER_CENTER, sub, egui::FontId::proportional(11.0), text.gamma_multiply(0.7 * a));
            } else {
                painter.rect(target.rect, 4.0, fill, stroke, StrokeKind::Inside);
                if is_hovered {
                    painter.text(target.rect.center(), egui::Align2::CENTER_CENTER, target.channel.name(), egui::FontId::proportional(18.0), stroke.color);
                }
            }
        }

        if ctx.input(|i| i.pointer.any_released()) {
            if let Some(target) = hovered.map(|i| &targets[i]).filter(|tg| tg.accepts && (!tg.is_box || t > 0.5)) {
                *app.spec.aes.get_mut(target.channel) = Some(drag.name.clone());
                app.selected = Some(element_for(target.channel));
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

/// One box per aesthetic the geom uses, in a centered row inside the panel.
fn box_rects(panel: egui::Rect, geom: ggsvg_core::Geom) -> Vec<(Channel, egui::Rect)> {
    let channels: Vec<Channel> = Channel::AESTHETICS.into_iter().filter(|&c| geom.uses(c)).collect();
    let n = channels.len() as f32;
    let total = n * BOX_SIZE.x + (n - 1.0).max(0.0) * BOX_GAP;
    let scale = (panel.width() * 0.9 / total).min(1.0);
    let (w, gap) = (BOX_SIZE * scale, BOX_GAP * scale);
    let mut x = panel.center().x - (n * w.x + (n - 1.0).max(0.0) * gap) / 2.0;
    channels
        .into_iter()
        .map(|c| {
            let r = egui::Rect::from_min_size(Pos2::new(x, panel.center().y - w.y / 2.0), w);
            x += w.x + gap;
            (c, r)
        })
        .collect()
}

/// Keeps the boxes up while the pointer is on one, even where it overhangs the panel.
fn aesthetic_boxes_contain(
    layout: &ggsvg_core::Layout,
    to_screen: &impl Fn(ggsvg_core::Rect) -> egui::Rect,
    geom: ggsvg_core::Geom,
    p: Pos2,
) -> bool {
    layout
        .rects(Element::Panel)
        .next()
        .is_some_and(|panel| box_rects(to_screen(panel), geom).iter().any(|(_, r)| r.contains(p)))
}
