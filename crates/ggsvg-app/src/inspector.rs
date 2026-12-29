//! The "Selection" tab: options for whichever chart element is selected.

use eframe::egui;
use ggsvg_core::spec::{BinY, SmoothMethod};
use ggsvg_core::{Channel, Coord, Element, Geom, Layer, LayerMapping, Linetype, Palette, Position, Shape, Transform};

use crate::app::App;
use crate::widgets::{
    self, check_row, chip, chips, color_button, column_combo, drag_row, enum_combo, label_override, layer_mapping, note, opt_slider, opt_value,
    row, section, subheading,
};
use crate::{geom_picker, sidebar, style, words};

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    // The parts of the chart, for getting to one without finding it on the chart.
    let mut parts = vec![("Layer", Element::Panel), ("X axis", Element::XAxis), ("Y axis", Element::YAxis)];
    if app.spec.horizontal_channel() == Channel::Y {
        parts[1].1 = Element::YAxis;
        parts[2].1 = Element::XAxis;
    }
    parts.extend([("Legend", Element::Legend), ("Titles", Element::Title)]);
    if !app.spec.facet.columns().is_empty() {
        parts.push(("Panels", Element::Strip));
    }
    let current = app.selected.map(|e| if matches!(e, Element::Subtitle | Element::Caption) { Element::Title } else { e });
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        for (name, element) in parts {
            if chip(ui, name, current == Some(element)).clicked() {
                app.select(element);
            }
        }
    });
    ui.add_space(4.0);
    let Some(element) = app.selected else {
        ui.weak("Click a part of the chart to change it, or choose one above.");
        return;
    };
    ui.heading(words::element(element, &app.spec));
    match element {
        Element::Title | Element::Subtitle | Element::Caption => sidebar::titles(ui, app),
        Element::XAxis => axis(ui, app, app.spec.horizontal_channel()),
        Element::YAxis => axis(ui, app, app.spec.vertical_channel()),
        Element::Panel => layer(ui, app),
        Element::Legend => legend(ui, app),
        Element::Strip => sidebar::facets(ui, app),
    }
}

fn axis(ui: &mut egui::Ui, app: &mut App, channel: Channel) {
    let df = app.df.as_ref();
    let spec = &app.spec;
    let is_x = channel == Channel::X;
    let computed = spec.layers.iter().find_map(|l| if is_x { l.geom.computed_x() } else { l.geom.computed_y(&l.params) });
    let shared = |c: &Channel| if is_x { c.is_x() } else { c.is_y() };
    let columns: Vec<(Channel, Vec<String>)> = Channel::ALL
        .into_iter()
        .filter(|c| shared(c) && (*c == channel || spec.uses(*c)))
        .map(|c| (c, widgets::plot_columns(df, spec, c)))
        .collect();
    // Limits start out at the data's own range.
    let (lo, hi) = columns
        .iter()
        .filter_map(|(c, _)| df?.numeric(spec.aes.get(*c)?).ok())
        .flatten()
        .filter(|v| v.is_finite())
        .fold(None, |r: Option<(f64, f64)>, &v| Some(r.map_or((v, v), |(lo, hi)| (lo.min(v), hi.max(v)))))
        .unwrap_or((0.0, 1.0));
    let speed = ((hi - lo) / 200.0).max(1e-4);

    if let Some(c) = computed {
        note(ui, format!("Worked out from the data ({c})."));
    }
    let default_label = spec.aes.get(channel).map(str::to_owned).or(computed.map(str::to_owned));
    for (c, cols) in &columns {
        let enabled = app.spec.uses(*c);
        let words = if *c == channel { ("Column", words::channel(*c).1) } else { words::channel(*c) };
        column_combo(ui, words, enabled, app.spec.aes.get_mut(*c), cols);
    }
    let label = if is_x { &mut app.spec.labels.x } else { &mut app.spec.labels.y };
    label_override(ui, ("Title", "The text beside the axis"), label, default_label.as_deref());

    let s = if is_x { &mut app.spec.scales.x } else { &mut app.spec.scales.y };
    enum_combo(ui, ("Scale", "ggplot2: scale transform"), &mut s.transform, &Transform::ALL, words::transform);
    row(ui, ("Tick marks", "Roughly how many. ggplot2: breaks"), |ui| ui.add(egui::Slider::new(&mut s.n_breaks, 2..=15)));

    ui.add_space(6.0);
    section(ui, "Range and zoom", false, |ui| {
        if let Coord::Cartesian { xlim, ylim, .. } = &mut app.spec.coord {
            let lim = if is_x { xlim } else { ylim };
            opt_value(ui, ("Zoom from", "ggplot2: coord_cartesian limits"), &mut lim.0, lo, speed);
            opt_value(ui, ("Zoom to", "ggplot2: coord_cartesian limits"), &mut lim.1, hi, speed);
            note(ui, "Zooming only changes the view.");
            ui.add_space(4.0);
        }
        opt_value(ui, ("Minimum", "ggplot2: scale limits"), &mut s.limits.0, lo, speed);
        opt_value(ui, ("Maximum", "ggplot2: scale limits"), &mut s.limits.1, hi, speed);
        note(ui, "Rows outside the minimum and maximum are left out, which also changes trend lines and counts.");
        ui.add_space(4.0);
        opt_value(ui, ("Padding", "Space at each end, as a share of the range. ggplot2: expand"), &mut s.expand, 0.05, 0.01);
    });
}

fn layer(ui: &mut egui::Ui, app: &mut App) {
    if app.spec.layers.is_empty() {
        return;
    }
    app.layer = app.layer.min(app.spec.layers.len() - 1);
    let single = app.spec.layers.len() == 1;
    let df = app.df.as_ref();
    let theme = app.spec.theme.clone();

    let l = &mut app.spec.layers[app.layer];
    row(ui, ("Chart type", "ggplot2: geom"), |ui| {
        let (rect, r) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ui.spacing().interact_size.y), egui::Sense::click());
        let name = words::geom(l.geom).0;
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Chart type: {name}")));
        let v = ui.style().interact(&r);
        ui.painter().rect(rect, 6.0, v.weak_bg_fill, v.bg_stroke, egui::StrokeKind::Inside);
        let picture = egui::Rect::from_center_size(egui::pos2(rect.left() + 18.0, rect.center().y), egui::vec2(18.0, 15.0));
        geom_picker::icon(ui.painter(), picture, l.geom, style::ACCENT);
        ui.painter().text(egui::pos2(rect.left() + 34.0, rect.center().y), egui::Align2::LEFT_CENTER, name, egui::FontId::proportional(13.0), v.text_color());
        ui.painter().text(egui::pos2(rect.right() - 9.0, rect.center().y), egui::Align2::RIGHT_CENTER, "▼", egui::FontId::proportional(8.0), style::TEXT);
        if let Some(g) = geom_picker::popup(&r, Some(l.geom)) {
            set_geom(l, g);
        }
    });
    note(ui, words::geom(l.geom).1);
    let geom = l.geom;

    subheading(ui, "Columns");
    for ch in Channel::ALL.into_iter().filter(|&c| geom.uses(c)) {
        let columns = widgets::geom_columns(df, geom, ch);
        // With one layer there is no difference between the layer's columns and the chart's.
        if single && *l.aes.get(ch) == LayerMapping::Inherit {
            column_combo(ui, words::channel(ch), true, app.spec.aes.get_mut(ch), &columns);
        } else {
            layer_mapping(ui, words::channel(ch), l.aes.get_mut(ch), app.spec.aes.get(ch), &columns);
        }
    }
    let plot_aes = &app.spec.aes;
    let missing: Vec<&str> = l.missing(plot_aes).map(|c| words::channel(c).0).collect();
    if !missing.is_empty() {
        ui.colored_label(style::WARN, format!("Needs a column for {}.", words::list(&missing)));
    }

    subheading(ui, "Appearance");
    let defaults = ggsvg_core::draw::defaults(geom, &ggsvg_core::Params::default(), &theme);
    // A column takes the place of a fixed value.
    let fixed = |c: Channel| geom.uses(c) && l.aes.resolve(plot_aes, c).is_none();
    let p = &mut l.params;
    if fixed(Channel::Color) {
        row(ui, words::channel(Channel::Color), |ui| color_button(ui, &mut p.color, defaults.color.as_deref()));
    }
    if fixed(Channel::Fill) {
        row(ui, words::channel(Channel::Fill), |ui| color_button(ui, &mut p.fill, defaults.fill.as_deref()));
    }
    if fixed(Channel::Alpha) {
        opt_slider(ui, words::channel(Channel::Alpha), &mut p.alpha, defaults.alpha.unwrap_or(1.0), 0.0..=1.0, 2);
    }
    if fixed(Channel::Size) {
        opt_slider(ui, words::channel(Channel::Size), &mut p.size, defaults.size, 0.1..=12.0, 1);
    }
    if !matches!(geom, Geom::Point | Geom::Jitter | Geom::Count | Geom::Qq | Geom::Text) {
        opt_slider(ui, ("Line width", "ggplot2: linewidth"), &mut p.linewidth, defaults.linewidth, 0.0..=5.0, 2);
    }
    if fixed(Channel::Shape) {
        let mut s = p.shape.unwrap_or(Shape::Circle);
        enum_combo(ui, words::channel(Channel::Shape), &mut s, &Shape::ALL, words::shape);
        p.shape = Some(s).filter(|s| *s != Shape::Circle);
    }
    if fixed(Channel::Linetype) {
        let mut s = p.linetype.unwrap_or(Linetype::Solid);
        enum_combo(ui, words::channel(Channel::Linetype), &mut s, &Linetype::PALETTE, words::linetype);
        p.linetype = Some(s).filter(|s| *s != Linetype::Solid);
    }

    subheading(ui, "Settings");
    settings(ui, l);
    note(ui, "Where marks share a spot");
    chips(ui, &mut l.position, &Position::ALL, words::position);
    let p = &mut l.params;
    match l.position {
        Position::Jitter => {
            opt_value(ui, ("Spread x", "ggplot2: jitter width"), &mut p.jitter_width, 0.4, 0.01);
            opt_value(ui, ("Spread y", "ggplot2: jitter height"), &mut p.jitter_height, 0.0, 0.01);
        }
        Position::Nudge => {
            drag_row(ui, ("Shift x", "ggplot2: nudge_x"), &mut p.nudge_x, 0.05);
            drag_row(ui, ("Shift y", "ggplot2: nudge_y"), &mut p.nudge_y, 0.05);
        }
        Position::Dodge => opt_value(ui, ("Spacing", "ggplot2: dodge width"), &mut p.dodge_width, 0.9, 0.01),
        _ => {}
    }
}

/// Changes a layer's chart type, with the arrangement that suits it.
pub fn set_geom(layer: &mut Layer, geom: Geom) {
    layer.geom = geom;
    layer.position = geom.default_position();
}

/// Options that only some chart types have.
fn settings(ui: &mut egui::Ui, l: &mut Layer) {
    let geom = l.geom;
    let p = &mut l.params;
    match geom {
        Geom::Histogram | Geom::Freqpoly | Geom::Bin2d => {
            row(ui, ("Bins", "How many ranges to split the data into. ggplot2: bins"), |ui| {
                ui.add_enabled(p.binwidth.is_none(), egui::Slider::new(&mut p.bins, 2..=100))
                    .on_disabled_hover_text("Set by the bin width")
            });
            opt_value(ui, ("Bin width", "Sets the bins by width instead of number. ggplot2: binwidth"), &mut p.binwidth, 1.0, 0.1);
            if geom != Geom::Bin2d {
                row(ui, ("Height shows", "ggplot2: after_stat(count) or after_stat(density)"), |ui| {
                    chips(ui, &mut p.bin_y, &[BinY::Count, BinY::Density], |b| (if b == BinY::Count { "Count" } else { "Density" }, ""))
                });
            }
        }
        Geom::Density | Geom::Violin => {
            row(ui, ("Smoothing", "Higher is smoother. ggplot2: adjust"), |ui| {
                ui.add(egui::Slider::new(&mut p.adjust, 0.1..=5.0).logarithmic(true).max_decimals(2))
            });
            if geom == Geom::Violin {
                check_row(ui, ("Trim ends", "Stop at the smallest and largest values. ggplot2: trim"), &mut p.trim);
            }
        }
        Geom::Smooth => {
            chips(ui, &mut p.method, &[None, Some(SmoothMethod::Lm), Some(SmoothMethod::Loess)], words::smooth_method);
            if p.method != Some(SmoothMethod::Lm) {
                row(ui, ("Smoothing", "Higher is smoother. ggplot2: span"), |ui| ui.add(egui::Slider::new(&mut p.span, 0.1..=2.0).max_decimals(2)));
            }
            check_row(ui, ("Confidence", "Show the confidence band. ggplot2: se"), &mut p.se);
            if p.se {
                row(ui, ("Level", "ggplot2: level"), |ui| ui.add(egui::Slider::new(&mut p.level, 0.5..=0.999).fixed_decimals(3)));
            }
        }
        Geom::Boxplot => {
            row(ui, ("Whiskers", "Longest whisker, in box heights (IQR). ggplot2: coef"), |ui| {
                ui.add(egui::Slider::new(&mut p.coef, 0.0..=5.0).max_decimals(2))
            });
            check_row(ui, ("Outliers", "Show points beyond the whiskers"), &mut p.outliers);
        }
        Geom::HLine => drag_row(ui, ("At y", "ggplot2: yintercept"), &mut p.yintercept, 0.1),
        Geom::VLine => drag_row(ui, ("At x", "ggplot2: xintercept"), &mut p.xintercept, 0.1),
        Geom::ABLine => {
            drag_row(ui, ("Start (y at 0)", "ggplot2: intercept"), &mut p.intercept, 0.1);
            drag_row(ui, ("Slope", "ggplot2: slope"), &mut p.slope, 0.01);
        }
        Geom::Rug => {
            row(ui, ("Tick length", "ggplot2: length"), |ui| ui.add(egui::Slider::new(&mut p.rug_length, 0.01..=0.2).max_decimals(2)));
        }
        _ => {}
    }
    if matches!(geom, Geom::Bar | Geom::Col | Geom::Boxplot | Geom::Violin | Geom::Tile | Geom::ErrorBar | Geom::Crossbar) {
        opt_slider(ui, ("Width", "ggplot2: width"), &mut p.width, if geom == Geom::ErrorBar { 0.5 } else { 0.9 }, 0.05..=1.0, 2);
    }
}

const LEGEND_CHANNELS: [Channel; 6] = [Channel::Color, Channel::Fill, Channel::Size, Channel::Alpha, Channel::Shape, Channel::Linetype];

fn legend(ui: &mut egui::Ui, app: &mut App) {
    let spec = &app.spec;
    let mapped: Vec<(Channel, String)> = LEGEND_CHANNELS
        .into_iter()
        .filter_map(|c| spec.layers.iter().find_map(|l| l.column(&spec.aes, c)).map(|col| (c, col.to_owned())))
        .collect();
    if mapped.is_empty() {
        ui.weak("There is no legend yet. Drag a column onto the chart and drop it on color, fill, size or shape to get one.");
        return;
    }
    let several = mapped.len() > 1;
    let theme = app.spec.theme.clone();
    for (ch, column) in mapped {
        let numeric = app.df.as_ref().and_then(|df| df.column(&column).ok()).is_some_and(|c| c.is_numeric());
        subheading(ui, &format!("{}: {column}", words::channel(ch).0));
        ui.push_id(ch.name(), |ui| {
            if let Some(title) = app.spec.labels.legend_mut(ch) {
                label_override(ui, ("Title", ""), title, Some(&column));
            }
            match ch {
                Channel::Color | Channel::Fill => {
                    let pal = if ch == Channel::Color { &mut app.spec.scales.color } else { &mut app.spec.scales.fill };
                    widgets::palette_combo(ui, ch, pal, &theme, numeric);
                    match pal {
                        Palette::Gradient { low, high } => {
                            gradient_color(ui, "Low", low);
                            gradient_color(ui, "High", high);
                        }
                        Palette::Gradient2 { low, mid, high, midpoint } => {
                            gradient_color(ui, "Low", low);
                            gradient_color(ui, "Middle", mid);
                            gradient_color(ui, "High", high);
                            drag_row(ui, ("Middle at", "The value given the middle color. ggplot2: midpoint"), midpoint, 0.1);
                        }
                        _ => {}
                    }
                }
                Channel::Size => range(ui, ("Sizes", "Smallest and largest. ggplot2: range"), &mut app.spec.scales.size_range, 0.1..=20.0),
                Channel::Alpha => range(ui, ("Opacity", "Lowest and highest. ggplot2: range"), &mut app.spec.scales.alpha_range, 0.0..=1.0),
                _ => {}
            }
        });
    }
    ui.add_space(6.0);
    if several {
        note(ui, "Legends for the same column are combined when their titles match.");
    }
    note(ui, "Position");
    chips(ui, &mut app.spec.theme.legend, &ggsvg_core::LegendPosition::ALL, words::legend_position);
}

fn gradient_color(ui: &mut egui::Ui, name: &'static str, color: &mut String) {
    let mut v = None;
    row(ui, (name, ""), |ui| color_button(ui, &mut v, Some(color)));
    if let Some(v) = v {
        *color = v;
    }
}

fn range(ui: &mut egui::Ui, words: words::Words, r: &mut (f64, f64), bounds: std::ops::RangeInclusive<f64>) {
    row(ui, words, |ui| {
        ui.add(egui::DragValue::new(&mut r.0).range(bounds.clone()).speed(0.05).max_decimals(2));
        ui.weak("to");
        ui.add(egui::DragValue::new(&mut r.1).range(bounds).speed(0.05).max_decimals(2));
    });
}
