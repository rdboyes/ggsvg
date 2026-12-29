//! The layer list: topmost layer first, as it appears on the chart.

use eframe::egui::{self, Rect, Sense};
use ggsvg_core::{Element, Layer, PlotSpec};

use crate::app::App;
use crate::{geom_picker, style, words};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Action {
    /// Draw later, over more layers.
    Raise,
    /// Draw earlier, under more layers.
    Lower,
    Duplicate,
    Remove,
}

/// Applies `action` to layer `i` and returns the layer to select afterwards.
fn apply(spec: &mut PlotSpec, i: usize, action: Action) -> usize {
    let layers = &mut spec.layers;
    match action {
        Action::Raise if i + 1 < layers.len() => {
            layers.swap(i, i + 1);
            i + 1
        }
        Action::Lower if i > 0 => {
            layers.swap(i, i - 1);
            i - 1
        }
        Action::Duplicate => {
            layers.insert(i + 1, layers[i].clone());
            i + 1
        }
        Action::Remove if layers.len() > 1 => {
            layers.remove(i);
            i.min(layers.len() - 1)
        }
        _ => i,
    }
}

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    ui.horizontal(|ui| {
        ui.heading("Layers");
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let add = ui.button("+ Add").on_hover_text("Draw something else on the same chart");
            if let Some(g) = geom_picker::popup(&add, None) {
                app.spec.layers.push(Layer::new(g));
                app.layer = app.spec.layers.len() - 1;
                app.select(Element::Panel);
            }
        });
    });
    let mut action = None;
    egui::ScrollArea::vertical().id_salt("layers").auto_shrink([false, true]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 4.0;
        for i in (0..app.spec.layers.len()).rev() {
            if let Some(a) = row(ui, app, i) {
                action = Some((i, a));
            }
        }
    });
    if let Some((i, a)) = action {
        app.layer = apply(&mut app.spec, i, a);
        app.select(Element::Panel);
    }
}

fn row(ui: &mut egui::Ui, app: &mut App, i: usize) -> Option<Action> {
    let n = app.spec.layers.len();
    let layer = &app.spec.layers[i];
    let (label, _, ggplot) = words::geom(layer.geom);
    let missing: Vec<&str> = layer.missing(&app.spec.aes).map(|c| words::channel(c).0).collect();
    let selected = app.layer == i && app.selected == Some(Element::Panel);

    let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), Sense::click());
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, format!("Layer: {label}")));
    let v = ui.style().interact_selectable(&r, selected);
    ui.painter().rect_filled(rect, 6.0, if selected { style::ACCENT_BG } else { v.weak_bg_fill });
    let picture = Rect::from_center_size(egui::pos2(rect.left() + 21.0, rect.center().y), egui::vec2(20.0, 16.0));
    geom_picker::icon(ui.painter(), picture, layer.geom, style::ACCENT);

    let mut action = None;
    let inner = Rect::from_min_max(egui::pos2(rect.left() + 40.0, rect.top()), rect.max - egui::vec2(6.0, 0.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::right_to_left(egui::Align::Center)), |ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        ui.spacing_mut().button_padding.x = 5.0;
        if selected || ui.rect_contains_pointer(rect) {
            let mut button = |text: &str, size: f32, tip: &str, enabled: bool, a: Action| {
                let b = ui.add_enabled(enabled, egui::Button::new(egui::RichText::new(text).size(size)).frame(false)).on_hover_text(tip);
                b.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tip));
                if b.clicked() {
                    action = Some(a);
                }
            };
            button("×", 17.0, "Remove layer", n > 1, Action::Remove);
            if n > 1 {
                button("▼", 9.0, "Send backward", i > 0, Action::Lower);
                button("▲", 9.0, "Bring forward", i + 1 < n, Action::Raise);
            }
        }
        if !missing.is_empty() {
            ui.colored_label(style::WARN, "⚠").on_hover_text(format!("Needs a column for {}", words::list(&missing)));
        }
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.add(egui::Label::new(egui::RichText::new(label).color(v.text_color())).truncate());
        });
    });

    if r.clicked() {
        app.layer = i;
        app.select(Element::Panel);
    }
    r.on_hover_text(format!("ggplot2: {ggplot}. Right-click for more.")).context_menu(|ui| {
        for (text, enabled, a) in [
            ("Bring forward", i + 1 < n, Action::Raise),
            ("Send backward", i > 0, Action::Lower),
            ("Duplicate", true, Action::Duplicate),
            ("Remove", n > 1, Action::Remove),
        ] {
            if ui.add_enabled(enabled, egui::Button::new(text)).clicked() {
                action = Some(a);
            }
        }
    });
    action
}

#[cfg(test)]
mod tests {
    use super::*;
    use ggsvg_core::Geom;

    fn spec(geoms: &[Geom]) -> PlotSpec {
        PlotSpec { layers: geoms.iter().map(|&g| Layer::new(g)).collect(), ..PlotSpec::default() }
    }

    fn geoms(s: &PlotSpec) -> Vec<Geom> {
        s.layers.iter().map(|l| l.geom).collect()
    }

    #[test]
    fn raising_draws_later_and_lowering_draws_earlier() {
        let mut s = spec(&[Geom::Point, Geom::Line]);
        assert_eq!(apply(&mut s, 0, Action::Raise), 1);
        assert_eq!(geoms(&s), [Geom::Line, Geom::Point]);
        assert_eq!(apply(&mut s, 1, Action::Lower), 0);
        assert_eq!(geoms(&s), [Geom::Point, Geom::Line]);
        assert_eq!(apply(&mut s, 0, Action::Lower), 0);
        assert_eq!(apply(&mut s, 1, Action::Raise), 1);
        assert_eq!(geoms(&s), [Geom::Point, Geom::Line]);
    }

    #[test]
    fn duplicate_goes_on_top_and_the_last_layer_stays() {
        let mut s = spec(&[Geom::Point, Geom::Line]);
        assert_eq!(apply(&mut s, 0, Action::Duplicate), 1);
        assert_eq!(geoms(&s), [Geom::Point, Geom::Point, Geom::Line]);
        assert_eq!(apply(&mut s, 2, Action::Remove), 1);
        assert_eq!(apply(&mut s, 1, Action::Remove), 0);
        assert_eq!(apply(&mut s, 0, Action::Remove), 0);
        assert_eq!(geoms(&s), [Geom::Point]);
    }
}
