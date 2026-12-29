//! Choosing a chart type from pictures.

use eframe::egui::{self, Color32, Pos2, Rect, Response, Shape, Stroke, StrokeKind};
use ggsvg_core::Geom;

use crate::{style, words};

const PER_ROW: usize = 4;
const TILE: egui::Vec2 = egui::vec2(88.0, 66.0);

/// The chart types offered up front on an empty chart.
pub const COMMON: [Geom; 6] = [Geom::Point, Geom::Line, Geom::Col, Geom::Bar, Geom::Histogram, Geom::Boxplot];

/// A popup with every chart type, opened by clicking `button`. Returns the one picked.
pub fn popup(button: &Response, current: Option<Geom>) -> Option<Geom> {
    let mut picked = None;
    egui::Popup::menu(button).layout(egui::Layout::top_down(egui::Align::Min)).gap(4.0).show(|ui| {
        egui::ScrollArea::vertical().max_height(430.0).show(ui, |ui| {
            for (group, geoms) in Geom::GROUPS {
                ui.label(egui::RichText::new(group).small().color(style::WEAK));
                egui::Grid::new(group).spacing([6.0, 6.0]).show(ui, |ui| {
                    for (i, &g) in geoms.iter().enumerate() {
                        if i > 0 && i % PER_ROW == 0 {
                            ui.end_row();
                        }
                        if tile(ui, g, current == Some(g)).clicked() {
                            picked = Some(g);
                        }
                    }
                });
                ui.add_space(4.0);
            }
        });
    });
    picked
}

/// A clickable picture of a chart type with its name below.
pub fn tile(ui: &mut egui::Ui, geom: Geom, selected: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(TILE, egui::Sense::click());
    let (label, about, ggplot) = words::geom(geom);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    let v = ui.style().interact_selectable(&r, selected);
    let fill = if selected { style::ACCENT_BG } else { v.weak_bg_fill };
    ui.painter().rect(rect, 6.0, fill, v.bg_stroke, StrokeKind::Inside);
    let picture = Rect::from_center_size(rect.center() - egui::vec2(0.0, 9.0), egui::vec2(34.0, 28.0));
    icon(ui.painter(), picture, geom, if selected { Color32::WHITE } else { style::ACCENT });
    let text = Pos2::new(rect.center().x, rect.bottom() - 11.0);
    ui.painter().text(text, egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(11.0), v.text_color());
    r.on_hover_ui(|ui| {
        ui.label(about);
        let needs: Vec<&str> = geom.required().iter().map(|&c| words::channel(c).0).collect();
        if !needs.is_empty() {
            ui.weak(format!("Needs: {}", words::list(&needs)));
        }
        ui.weak(format!("ggplot2: {ggplot}"));
    })
}

/// Draws a small picture of `geom` inside `rect`.
pub fn icon(painter: &egui::Painter, rect: Rect, geom: Geom, color: Color32) {
    // Coordinates run 0–1, with y pointing up like in a chart.
    let p = |x: f32, y: f32| Pos2::new(rect.left() + x * rect.width(), rect.bottom() - y * rect.height());
    let k = rect.height() / 28.0;
    let stroke = Stroke::new((1.8 * k).max(1.2), color);
    let faint = color.gamma_multiply(0.35);
    let dot = |x, y, r: f32| {
        painter.circle_filled(p(x, y), (r * k).max(1.1), color);
    };
    let line = |pts: &[(f32, f32)]| {
        painter.add(Shape::line(pts.iter().map(|&(x, y)| p(x, y)).collect(), stroke));
    };
    let bar = |x0, y0, x1, y1, fill| {
        painter.rect_filled(Rect::from_two_pos(p(x0, y0), p(x1, y1)), 1.0, fill);
    };
    let outline = |x0, y0, x1, y1| {
        painter.rect(Rect::from_two_pos(p(x0, y0), p(x1, y1)), 1.0, faint, stroke, StrokeKind::Inside);
    };
    // The area between two curves sampled at the same x values.
    let band = |upper: &[(f32, f32)], lower: &[f32]| {
        for (i, w) in upper.windows(2).enumerate() {
            let quad = vec![p(w[0].0, w[0].1), p(w[1].0, w[1].1), p(w[1].0, lower[i + 1]), p(w[0].0, lower[i])];
            painter.add(Shape::convex_polygon(quad, faint, Stroke::NONE));
        }
    };
    let bell: Vec<(f32, f32)> = (0..=16)
        .map(|i| {
            let x = i as f32 / 16.0;
            (x, 0.05 + 0.85 * (-((x - 0.5) / 0.2).powi(2) / 2.0).exp())
        })
        .collect();
    let zigzag = [(0.0, 0.2), (0.3, 0.6), (0.6, 0.4), (1.0, 0.9)];
    match geom {
        Geom::Point => [(0.1, 0.2), (0.3, 0.45), (0.5, 0.35), (0.6, 0.7), (0.9, 0.85)].iter().for_each(|&(x, y)| dot(x, y, 2.4)),
        Geom::Jitter => {
            for (x, y) in [(0.18, 0.2), (0.3, 0.4), (0.2, 0.6), (0.32, 0.8), (0.7, 0.3), (0.84, 0.5), (0.72, 0.7), (0.82, 0.92)] {
                dot(x, y, 2.0);
            }
        }
        Geom::Count => [(0.15, 0.25, 2.0), (0.45, 0.55, 5.0), (0.85, 0.8, 3.4)].iter().for_each(|&(x, y, r)| dot(x, y, r)),
        Geom::Line => line(&zigzag),
        Geom::Path => line(&[(0.1, 0.3), (0.5, 0.9), (0.9, 0.6), (0.6, 0.2), (0.35, 0.5)]),
        Geom::Step => line(&[(0.0, 0.1), (0.3, 0.1), (0.3, 0.45), (0.65, 0.45), (0.65, 0.85), (1.0, 0.85)]),
        Geom::Area => {
            band(&zigzag, &[0.0; 4]);
            line(&zigzag);
        }
        Geom::Ribbon => {
            band(&[(0.0, 0.5), (0.35, 0.85), (0.7, 0.65), (1.0, 1.0)], &[0.1, 0.4, 0.25, 0.55]);
            line(&[(0.0, 0.3), (0.35, 0.62), (0.7, 0.45), (1.0, 0.78)]);
        }
        Geom::Bar => {
            for (i, n) in [2, 4, 3].into_iter().enumerate() {
                let x = 0.08 + i as f32 * 0.32;
                for j in 0..n {
                    let y = j as f32 * 0.24;
                    bar(x, y, x + 0.22, y + 0.18, color);
                }
            }
        }
        Geom::Col => [(0.08, 0.45), (0.4, 0.95), (0.72, 0.65)].iter().for_each(|&(x, h)| bar(x, 0.0, x + 0.22, h, color)),
        Geom::Histogram => {
            for (i, h) in [0.2, 0.5, 0.95, 0.7, 0.3].into_iter().enumerate() {
                let x = i as f32 * 0.2;
                bar(x, 0.0, x + 0.18, h, color);
            }
        }
        Geom::Freqpoly => line(&[(0.0, 0.05), (0.2, 0.35), (0.45, 0.95), (0.7, 0.5), (1.0, 0.1)]),
        Geom::Density => {
            band(&bell, &[0.0; 17]);
            line(&bell);
        }
        Geom::Boxplot => {
            for (x, d) in [(0.25, 0.0), (0.75, 0.15)] {
                line(&[(x, d), (x, 0.8 + d)]);
                bar(x - 0.17, 0.22 + d, x + 0.17, 0.6 + d, style::RAISED);
                outline(x - 0.17, 0.22 + d, x + 0.17, 0.6 + d);
                line(&[(x - 0.17, 0.4 + d), (x + 0.17, 0.4 + d)]);
            }
        }
        Geom::Violin => {
            for cx in [0.25, 0.75] {
                let side = |s: f32| (0..=16).map(move |i| (cx + s * (0.02 + 0.2 * (i as f32 / 16.0 * std::f32::consts::PI).sin().powi(2)), i as f32 / 16.0));
                let pts: Vec<(f32, f32)> = side(1.0).chain(side(-1.0).collect::<Vec<_>>().into_iter().rev()).collect();
                line(&pts);
            }
        }
        Geom::Smooth => {
            let curve: Vec<(f32, f32)> = (0..=10).map(|i| i as f32 / 10.0).map(|x| (x, 0.15 + 0.65 * x * x * (3.0 - 2.0 * x))).collect();
            let upper: Vec<(f32, f32)> = curve.iter().map(|&(x, y)| (x, y + 0.1 + 0.3 * (x - 0.5).abs())).collect();
            let lower: Vec<f32> = curve.iter().map(|&(x, y)| y - 0.1 - 0.3 * (x - 0.5).abs()).collect();
            band(&upper, &lower);
            line(&curve);
        }
        Geom::Text | Geom::Label => {
            if geom == Geom::Label {
                outline(0.05, 0.05, 0.95, 0.95);
            }
            painter.text(rect.center(), egui::Align2::CENTER_CENTER, "Abc", style::semibold_font(13.0 * k.max(0.7)), color);
        }
        Geom::Tile | Geom::Bin2d => {
            let cells = [0.3, 0.7, 0.45, 0.9, 0.55, 0.25, 0.6, 1.0, 0.4];
            for (i, a) in cells.into_iter().enumerate() {
                let (x, y) = ((i % 3) as f32 * 0.34, (i / 3) as f32 * 0.34);
                // Empty cells tell a binned heatmap from a plain one.
                if geom == Geom::Tile || a > 0.42 {
                    bar(x, y, x + 0.3, y + 0.3, color.gamma_multiply(a));
                }
            }
        }
        Geom::Rect => {
            outline(0.0, 0.1, 0.55, 0.6);
            outline(0.4, 0.4, 1.0, 0.95);
        }
        Geom::Segment => {
            line(&[(0.05, 0.2), (0.5, 0.45)]);
            line(&[(0.2, 0.7), (0.6, 0.95)]);
            line(&[(0.55, 0.1), (0.95, 0.6)]);
        }
        Geom::HLine => line(&[(0.0, 0.5), (1.0, 0.5)]),
        Geom::VLine => line(&[(0.5, 0.0), (0.5, 1.0)]),
        Geom::ABLine => line(&[(0.0, 0.1), (1.0, 0.9)]),
        Geom::ErrorBar | Geom::LineRange | Geom::PointRange | Geom::Crossbar => {
            for (x, lo, hi) in [(0.2, 0.1, 0.6), (0.5, 0.35, 0.95), (0.8, 0.2, 0.75)] {
                let mid = (lo + hi) / 2.0;
                if geom == Geom::Crossbar {
                    outline(x - 0.12, lo, x + 0.12, hi);
                    line(&[(x - 0.12, mid), (x + 0.12, mid)]);
                    continue;
                }
                line(&[(x, lo), (x, hi)]);
                if geom == Geom::ErrorBar {
                    line(&[(x - 0.1, lo), (x + 0.1, lo)]);
                    line(&[(x - 0.1, hi), (x + 0.1, hi)]);
                }
                if geom == Geom::PointRange {
                    dot(x, mid, 3.0);
                }
            }
        }
        Geom::Rug => {
            for x in [0.1, 0.2, 0.35, 0.42, 0.5, 0.7, 0.9] {
                line(&[(x, 0.0), (x, 0.3)]);
            }
            dot(0.35, 0.6, 2.0);
            dot(0.7, 0.85, 2.0);
        }
        Geom::Qq => {
            painter.line_segment([p(0.0, 0.05), p(1.0, 0.95)], Stroke::new(stroke.width, faint));
            for (x, y) in [(0.05, 0.02), (0.3, 0.33), (0.5, 0.5), (0.7, 0.67), (0.95, 0.98)] {
                dot(x, y, 2.0);
            }
        }
        Geom::Ecdf => line(&[(0.0, 0.02), (0.2, 0.02), (0.2, 0.25), (0.4, 0.25), (0.4, 0.6), (0.6, 0.6), (0.6, 0.85), (0.8, 0.85), (0.8, 1.0), (1.0, 1.0)]),
    }
}
