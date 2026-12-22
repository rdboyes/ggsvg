//! Right sidebar: options for whichever chart element is selected.

use eframe::egui;
use ggsvg_core::spec::{BinY, SmoothMethod};
use ggsvg_core::{Channel, Coord, Element, Geom, Linetype, Palette, Position, Shape, Transform};

use crate::app::App;
use crate::sidebar;
use crate::widgets::{self, color_button, column_combo, enum_combo, label_override, layer_mapping, opt_slider, opt_value};

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    let Some(element) = app.selected else {
        ui.heading("Options");
        ui.add_space(4.0);
        ui.label("Click part of the chart — the title, an axis, the plot area, a facet strip or the legend — to edit it here.");
        ui.add_space(6.0);
        ui.weak("Drag a column from the bar above onto an axis to plot it, or onto the plot area to map it to color, fill, size, shape and more.");
        return;
    };
    let h = app.spec.horizontal_channel();
    let v = app.spec.vertical_channel();
    ui.horizontal(|ui| {
        ui.heading(match element {
            Element::Title | Element::Subtitle | Element::Caption => "Labels".to_string(),
            Element::XAxis => format!("Horizontal axis ({})", h.name()),
            Element::YAxis => format!("Vertical axis ({})", v.name()),
            Element::Panel => "Layer".to_string(),
            Element::Legend => "Legend".to_string(),
            Element::Strip => "Facets".to_string(),
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button("✕").on_hover_text("Deselect").clicked() {
                app.selected = None;
            }
        });
    });
    ui.add_space(4.0);
    match element {
        Element::Title | Element::Subtitle | Element::Caption => labels(ui, app),
        Element::XAxis => axis(ui, app, h),
        Element::YAxis => axis(ui, app, v),
        Element::Panel => layer(ui, app),
        Element::Legend => legend(ui, app),
        Element::Strip => sidebar::facets(ui, app),
    }
}

fn grid(ui: &mut egui::Ui, id: &str, add: impl FnOnce(&mut egui::Ui)) {
    egui::Grid::new(id).num_columns(2).spacing([8.0, 6.0]).show(ui, add);
}

fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(8.0);
    ui.strong(title);
    ui.add_space(2.0);
}

fn labels(ui: &mut egui::Ui, app: &mut App) {
    let l = &mut app.spec.labels;
    grid(ui, "labels", |ui| {
        for (name, value, hint) in [("title", &mut l.title, "No title"), ("subtitle", &mut l.subtitle, "No subtitle"), ("caption", &mut l.caption, "No caption")] {
            ui.label(name);
            ui.add(egui::TextEdit::singleline(value).hint_text(hint));
            ui.end_row();
        }
    });
}

fn axis(ui: &mut egui::Ui, app: &mut App, channel: Channel) {
    let df = app.df.as_ref();
    let spec = &app.spec;
    let used = spec.uses(channel);
    let computed = spec.layers.iter().find_map(|l| if channel == Channel::X { l.geom.computed_x() } else { l.geom.computed_y(&l.params) });
    let extra: Vec<Channel> = match channel {
        Channel::X => vec![Channel::Xmin, Channel::Xmax, Channel::Xend],
        _ => vec![Channel::Ymin, Channel::Ymax, Channel::Yend],
    }
    .into_iter()
    .filter(|&c| spec.uses(c))
    .collect();
    let columns: Vec<(Channel, Vec<String>)> =
        std::iter::once(channel).chain(extra.iter().copied()).map(|c| (c, widgets::plot_columns(df, spec, c))).collect();
    if let Some(c) = computed {
        ui.weak(format!("Some layers compute this axis ({c})."));
    }
    let default_label = spec.aes.get(channel).map(str::to_owned).or(computed.map(str::to_owned));
    grid(ui, "axis-cols", |ui| {
        for (c, cols) in &columns {
            let enabled = *c != channel || used;
            column_combo(ui, c.name(), enabled, app.spec.aes.get_mut(*c), cols);
        }
        let label = if channel == Channel::X { &mut app.spec.labels.x } else { &mut app.spec.labels.y };
        label_override(ui, "label", label, default_label.as_deref());
    });

    section(ui, "Scale");
    let s = if channel == Channel::X { &mut app.spec.scales.x } else { &mut app.spec.scales.y };
    grid(ui, "axis-scale", |ui| {
        ui.label("transform");
        enum_combo(ui, ("transform", channel), &mut s.transform, &Transform::ALL, |t| t.name().to_owned());
        ui.end_row();
        opt_value(ui, "minimum", &mut s.limits.0, 0.0, 0.1);
        opt_value(ui, "maximum", &mut s.limits.1, 1.0, 0.1);
        ui.label("breaks");
        ui.add(egui::Slider::new(&mut s.n_breaks, 2..=15).text("≈"));
        ui.end_row();
        opt_value(ui, "expand", &mut s.expand, 0.05, 0.01);
    });
    ui.weak("Limits drop data outside them. Expand adds a fraction of the range (units for text columns).");

    if let Coord::Cartesian { xlim, ylim, .. } = &mut app.spec.coord {
        section(ui, "Zoom");
        let lim = if channel == Channel::X { xlim } else { ylim };
        grid(ui, "axis-zoom", |ui| {
            opt_value(ui, "from", &mut lim.0, 0.0, 0.1);
            opt_value(ui, "to", &mut lim.1, 1.0, 0.1);
        });
        ui.weak("Zooming keeps all data (stats are unchanged); it only clips the view.");
    }
}

fn layer(ui: &mut egui::Ui, app: &mut App) {
    if app.spec.layers.is_empty() {
        return;
    }
    app.layer = app.layer.min(app.spec.layers.len() - 1);
    let names: Vec<String> = app.spec.layers.iter().enumerate().map(|(i, l)| format!("{}. {}", i + 1, l.geom.name())).collect();
    grid(ui, "layer-head", |ui| {
        if names.len() > 1 {
            ui.label("layer");
            egui::ComboBox::from_id_salt("layer-pick").selected_text(&names[app.layer]).width(160.0).show_ui(ui, |ui| {
                for (i, n) in names.iter().enumerate() {
                    ui.selectable_value(&mut app.layer, i, n);
                }
            });
            ui.end_row();
        }
        let l = &mut app.spec.layers[app.layer];
        ui.label("geom");
        ui.menu_button(format!("{} ⏷", l.geom.name()), |ui| {
            sidebar::geom_menu(ui, |g| {
                l.geom = g;
                l.position = g.default_position();
            });
        });
        ui.end_row();
        ui.label("position");
        enum_combo(ui, "position", &mut l.position, &Position::ALL, |p| p.name().to_owned());
        ui.end_row();
    });

    let df = app.df.as_ref();
    let plot_aes = app.spec.aes.clone();
    let l = &mut app.spec.layers[app.layer];
    let geom = l.geom;

    section(ui, "Mappings");
    grid(ui, "layer-aes", |ui| {
        for ch in ggsvg_core::Channel::ALL.into_iter().filter(|&c| geom.uses(c)) {
            let columns = widgets::geom_columns(df, geom, ch);
            layer_mapping(ui, ("map", ch), ch.name(), l.aes.get_mut(ch), plot_aes.get(ch), &columns);
        }
    });
    let missing: Vec<&str> = l.missing(&plot_aes).map(|c| c.name()).collect();
    if !missing.is_empty() {
        ui.colored_label(ui.visuals().warn_fg_color, format!("Needs a column for {}.", missing.join(", ")));
    }

    section(ui, "Constants");
    ui.weak("Used where nothing is mapped.");
    let theme = app.spec.theme.clone();
    let defaults = ggsvg_core::draw::defaults(geom, &ggsvg_core::Params::default(), &theme);
    let unmapped = |c: Channel| l.aes.resolve(&plot_aes, c).is_none();
    let p = &mut l.params;
    grid(ui, "layer-constants", |ui| {
        if geom.uses(Channel::Color) && unmapped(Channel::Color) {
            ui.label("color");
            ui.horizontal(|ui| color_button(ui, &mut p.color, defaults.color.as_deref()));
            ui.end_row();
        }
        if geom.uses(Channel::Fill) && unmapped(Channel::Fill) {
            ui.label("fill");
            ui.horizontal(|ui| color_button(ui, &mut p.fill, defaults.fill.as_deref()));
            ui.end_row();
        }
        if geom.uses(Channel::Alpha) && unmapped(Channel::Alpha) {
            ui.label("alpha");
            ui.horizontal(|ui| opt_slider(ui, &mut p.alpha, defaults.alpha.unwrap_or(1.0), 0.0..=1.0, 2));
            ui.end_row();
        }
        if geom.uses(Channel::Size) && unmapped(Channel::Size) {
            ui.label("size");
            ui.horizontal(|ui| opt_slider(ui, &mut p.size, defaults.size, 0.1..=12.0, 1));
            ui.end_row();
        }
        if !matches!(geom, Geom::Point | Geom::Jitter | Geom::Count | Geom::Qq | Geom::Text) {
            ui.label("line width");
            ui.horizontal(|ui| opt_slider(ui, &mut p.linewidth, defaults.linewidth, 0.0..=5.0, 2));
            ui.end_row();
        }
        if geom.uses(Channel::Shape) && unmapped(Channel::Shape) {
            ui.label("shape");
            let mut s = p.shape.unwrap_or(Shape::Circle);
            enum_combo(ui, "shape", &mut s, &Shape::ALL, |s| s.name().to_owned());
            p.shape = Some(s).filter(|s| *s != Shape::Circle);
            ui.end_row();
        }
        if geom.uses(Channel::Linetype) && unmapped(Channel::Linetype) {
            ui.label("line type");
            let mut s = p.linetype.unwrap_or(Linetype::Solid);
            enum_combo(ui, "linetype", &mut s, &Linetype::PALETTE, |s| s.name().to_owned());
            p.linetype = Some(s).filter(|s| *s != Linetype::Solid);
            ui.end_row();
        }
    });

    let position = l.position;
    let has_params = matches!(
        geom,
        Geom::Histogram | Geom::Freqpoly | Geom::Bin2d | Geom::Density | Geom::Violin | Geom::Smooth | Geom::Boxplot | Geom::Bar | Geom::Col
            | Geom::Tile | Geom::ErrorBar | Geom::Crossbar | Geom::HLine | Geom::VLine | Geom::ABLine | Geom::Rug
    ) || matches!(position, Position::Jitter | Position::Nudge | Position::Dodge);
    if !has_params {
        return;
    }
    section(ui, "Settings");
    grid(ui, "layer-params", |ui| {
        match geom {
            Geom::Histogram | Geom::Freqpoly | Geom::Bin2d => {
                ui.label("bins");
                ui.add(egui::Slider::new(&mut p.bins, 2..=100));
                ui.end_row();
                opt_value(ui, "bin width", &mut p.binwidth, 1.0, 0.1);
                if geom != Geom::Bin2d {
                    ui.label("height");
                    enum_combo(ui, "bin-y", &mut p.bin_y, &[BinY::Count, BinY::Density], |b| {
                        if b == BinY::Count { "count" } else { "density" }.to_owned()
                    });
                    ui.end_row();
                }
            }
            Geom::Density | Geom::Violin => {
                ui.label("bandwidth ×");
                ui.add(egui::Slider::new(&mut p.adjust, 0.1..=5.0).logarithmic(true));
                ui.end_row();
                if geom == Geom::Violin {
                    ui.label("trim tails");
                    ui.checkbox(&mut p.trim, "");
                    ui.end_row();
                }
            }
            Geom::Smooth => {
                ui.label("method");
                let mut m = p.method;
                egui::ComboBox::from_id_salt("smooth-method")
                    .selected_text(match m {
                        None => "auto",
                        Some(SmoothMethod::Lm) => "linear (lm)",
                        Some(SmoothMethod::Loess) => "loess",
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut m, None, "auto").on_hover_text("loess under 1000 points, otherwise linear");
                        ui.selectable_value(&mut m, Some(SmoothMethod::Lm), "linear (lm)");
                        ui.selectable_value(&mut m, Some(SmoothMethod::Loess), "loess");
                    });
                p.method = m;
                ui.end_row();
                if p.method != Some(SmoothMethod::Lm) {
                    ui.label("span");
                    ui.add(egui::Slider::new(&mut p.span, 0.1..=2.0));
                    ui.end_row();
                }
                ui.label("confidence band");
                ui.checkbox(&mut p.se, "");
                ui.end_row();
                if p.se {
                    ui.label("level");
                    ui.add(egui::Slider::new(&mut p.level, 0.5..=0.999).fixed_decimals(3));
                    ui.end_row();
                }
            }
            Geom::Boxplot => {
                ui.label("whisker × IQR");
                ui.add(egui::Slider::new(&mut p.coef, 0.0..=5.0));
                ui.end_row();
                ui.label("outliers");
                ui.checkbox(&mut p.outliers, "");
                ui.end_row();
            }
            Geom::HLine => {
                ui.label("y intercept");
                ui.add(egui::DragValue::new(&mut p.yintercept).speed(0.1));
                ui.end_row();
            }
            Geom::VLine => {
                ui.label("x intercept");
                ui.add(egui::DragValue::new(&mut p.xintercept).speed(0.1));
                ui.end_row();
            }
            Geom::ABLine => {
                ui.label("intercept");
                ui.add(egui::DragValue::new(&mut p.intercept).speed(0.1));
                ui.end_row();
                ui.label("slope");
                ui.add(egui::DragValue::new(&mut p.slope).speed(0.01));
                ui.end_row();
            }
            Geom::Rug => {
                ui.label("length");
                ui.add(egui::Slider::new(&mut p.rug_length, 0.01..=0.2));
                ui.end_row();
            }
            _ => {}
        }
        if matches!(geom, Geom::Bar | Geom::Col | Geom::Boxplot | Geom::Violin | Geom::Tile | Geom::ErrorBar | Geom::Crossbar) {
            ui.label("width");
            ui.horizontal(|ui| opt_slider(ui, &mut p.width, if geom == Geom::ErrorBar { 0.5 } else { 0.9 }, 0.05..=1.0, 2));
            ui.end_row();
        }
        match position {
            Position::Jitter => {
                opt_value(ui, "jitter width", &mut p.jitter_width, 0.4, 0.01);
                opt_value(ui, "jitter height", &mut p.jitter_height, 0.0, 0.01);
            }
            Position::Nudge => {
                ui.label("nudge x");
                ui.add(egui::DragValue::new(&mut p.nudge_x).speed(0.05));
                ui.end_row();
                ui.label("nudge y");
                ui.add(egui::DragValue::new(&mut p.nudge_y).speed(0.05));
                ui.end_row();
            }
            Position::Dodge => opt_value(ui, "dodge width", &mut p.dodge_width, 0.9, 0.01),
            _ => {}
        }
    });
}

const LEGEND_CHANNELS: [Channel; 6] = [Channel::Color, Channel::Fill, Channel::Size, Channel::Alpha, Channel::Shape, Channel::Linetype];

fn legend(ui: &mut egui::Ui, app: &mut App) {
    let spec = &app.spec;
    let mapped: Vec<(Channel, String)> = LEGEND_CHANNELS
        .into_iter()
        .filter_map(|c| spec.layers.iter().find_map(|l| l.column(&spec.aes, c)).map(|col| (c, col.to_owned())))
        .collect();
    if mapped.is_empty() {
        ui.label("Nothing is mapped to color, fill, size, alpha, shape or line type, so there is no legend.");
        return;
    }
    ui.weak("Aesthetics mapped to the same column share a legend when their titles match.");
    for (ch, column) in mapped {
        let numeric = app.df.as_ref().and_then(|df| df.column(&column).ok()).is_some_and(|c| c.is_numeric());
        section(ui, &format!("{} — {column}", ch.name()));
        grid(ui, &format!("legend-{}", ch.name()), |ui| {
            if let Some(title) = app.spec.labels.legend_mut(ch) {
                label_override(ui, "title", title, Some(&column));
            }
            match ch {
                Channel::Color | Channel::Fill => {
                    let pal = if ch == Channel::Color { &mut app.spec.scales.color } else { &mut app.spec.scales.fill };
                    ui.label("palette");
                    egui::ComboBox::from_id_salt(("palette", ch)).selected_text(pal.name()).width(160.0).show_ui(ui, |ui| {
                        for p in ggsvg_core::palette::choices(!numeric) {
                            let name = p.name();
                            if ui.selectable_label(*pal == p, name).clicked() {
                                *pal = p;
                            }
                        }
                    });
                    ui.end_row();
                    match pal {
                        Palette::Gradient { low, high } => {
                            for (name, c) in [("low", low), ("high", high)] {
                                ui.label(name);
                                let mut v = Some(c.clone());
                                ui.horizontal(|ui| color_button(ui, &mut v, None));
                                *c = v.unwrap_or_else(|| c.clone());
                                ui.end_row();
                            }
                        }
                        Palette::Gradient2 { low, mid, high, midpoint } => {
                            for (name, c) in [("low", low), ("mid", mid), ("high", high)] {
                                ui.label(name);
                                let mut v = Some(c.clone());
                                ui.horizontal(|ui| color_button(ui, &mut v, None));
                                *c = v.unwrap_or_else(|| c.clone());
                                ui.end_row();
                            }
                            ui.label("midpoint");
                            ui.add(egui::DragValue::new(midpoint).speed(0.1));
                            ui.end_row();
                        }
                        _ => {}
                    }
                }
                Channel::Size => range(ui, "sizes", &mut app.spec.scales.size_range, 0.1..=20.0),
                Channel::Alpha => range(ui, "alphas", &mut app.spec.scales.alpha_range, 0.0..=1.0),
                _ => {}
            }
        });
    }
}

fn range(ui: &mut egui::Ui, label: &str, r: &mut (f64, f64), bounds: std::ops::RangeInclusive<f64>) {
    ui.label(label);
    ui.horizontal(|ui| {
        ui.add(egui::DragValue::new(&mut r.0).range(bounds.clone()).speed(0.05));
        ui.label("to");
        ui.add(egui::DragValue::new(&mut r.1).range(bounds).speed(0.05));
    });
    ui.end_row();
}
