//! Drives the whole window with simulated input, without a display.

use eframe::egui::{self, Pos2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use ggsvg_core::{Channel, Element, Facet, Geom, Layer, Theme};

use crate::app::{App, Tab};

type Window = Harness<'static, App>;

fn window(csv: Option<&str>, size: [f32; 2]) -> Window {
    let path = csv.map(|f| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/data").join(f));
    let mut w = Harness::builder().with_size(size).with_step_dt(1.0 / 30.0).build_eframe(move |cc| {
        crate::style::install(&cc.egui_ctx);
        App::new(path)
    });
    settle(&mut w);
    w
}

fn open() -> Window {
    window(Some("mixed.csv"), [1240.0, 780.0])
}

/// Long enough for animations to end and for an undo step to be recorded.
fn settle(w: &mut Window) {
    w.run_steps(25);
}

fn click(w: &mut Window, label: &str) {
    w.get_by_label(label).click();
    settle(w);
}

/// Drags in small steps, like a hand does.
fn drag(w: &mut Window, from: Pos2, to: Pos2) {
    w.hover_at(from);
    w.step();
    w.drag_at(from);
    w.step();
    for i in 1..=10 {
        w.hover_at(from.lerp(to, i as f32 / 10.0));
        w.run_steps(2);
    }
    // Let the drop boxes fade in.
    w.run_steps(10);
}

fn drop(w: &mut Window, at: Pos2) {
    w.drop_at(at);
    settle(w);
}

fn center(w: &Window, label: &str) -> Pos2 {
    w.get_by_label(label).rect().center()
}

fn chart_with(w: &mut Window, map: &[(Channel, &str)]) {
    for &(c, col) in map {
        w.state_mut().spec.aes.set(c, col);
    }
    settle(w);
    assert!(w.state().svg.is_ok(), "{:?}", w.state().svg);
}

fn scatter() -> Window {
    let mut w = open();
    chart_with(&mut w, &[(Channel::X, "body_mass_g"), (Channel::Y, "bill_length_mm")]);
    w
}

/// Where the middle of a chart element is on screen.
fn on_screen(w: &Window, element: Element) -> Pos2 {
    let app = w.state();
    let r = app.layout.bounds(element).expect("element is drawn");
    let scale = app.chart_rect.width() / app.spec.width as f32;
    app.chart_rect.min + egui::vec2((r.x0 + r.x1) as f32, (r.y0 + r.y1) as f32) / 2.0 * scale
}

#[test]
fn columns_can_be_chosen_by_drag_or_by_click() {
    let mut w = open();
    assert_eq!(w.state().spec.missing(), [Channel::X, Channel::Y]);
    let (from, to) = (center(&w, "Column: body_mass_g"), center(&w, "Choose X axis"));
    drag(&mut w, from, to);
    drop(&mut w, to);
    assert_eq!(w.state().spec.aes.get(Channel::X), Some("body_mass_g"));

    click(&mut w, "Choose Y axis");
    // The column is now both in the list and in the menu that just opened.
    w.get_all_by_label("bill_length_mm").last().unwrap().click();
    settle(&mut w);
    assert_eq!(w.state().spec.aes.get(Channel::Y), Some("bill_length_mm"));
    assert!(w.state().svg.is_ok());
}

#[test]
fn columns_drop_on_axes_aesthetics_and_strips() {
    let mut w = scatter();
    let (from, axis) = (center(&w, "Column: bill_length_mm"), on_screen(&w, Element::XAxis));
    drag(&mut w, from, axis);
    drop(&mut w, axis);
    assert_eq!(w.state().spec.aes.get(Channel::X), Some("bill_length_mm"));
    assert_eq!(w.state().selected, Some(Element::XAxis));
    assert!(w.state().tab == Tab::Selection);

    let (from, panel) = (center(&w, "Column: species"), on_screen(&w, Element::Panel));
    // The boxes are in two columns, with Shape in the middle right.
    let shape = panel + egui::vec2(70.0, 0.0);
    drag(&mut w, from, shape);
    drop(&mut w, shape);
    assert_eq!(w.state().spec.aes.get(Channel::Shape), Some("species"));

    w.state_mut().spec.facet = Facet::Wrap { column: "species".into(), ncol: Some(1), scales: Default::default() };
    settle(&mut w);
    let r = w.state().layout.rects(Element::Strip).next().unwrap();
    let scale = w.state().chart_rect.width() / w.state().spec.width as f32;
    let strip = w.state().chart_rect.min + egui::vec2((r.x0 + r.x1) as f32, (r.y0 + r.y1) as f32) / 2.0 * scale;
    let from = center(&w, "Column: body_mass_g");
    drag(&mut w, from, strip);
    drop(&mut w, strip);
    assert_eq!(w.state().spec.facet.columns(), ["body_mass_g"]);
}

#[test]
fn the_column_menu_and_badges_assign_and_unassign() {
    let mut w = scatter();
    click(&mut w, "Column: species");
    click(&mut w, "Shape");
    assert_eq!(w.state().spec.aes.get(Channel::Shape), Some("species"));
    click(&mut w, "Shape  ×");
    assert_eq!(w.state().spec.aes.get(Channel::Shape), None);
    assert_eq!(w.state().spec.aes.get(Channel::X), Some("body_mass_g"));
}

#[test]
fn undo_and_redo_restore_the_chart_and_keep_the_layer_valid() {
    let mut w = scatter();
    w.state_mut().spec.layers.push(Layer::new(Geom::Smooth));
    w.state_mut().layer = 1;
    settle(&mut w);
    w.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    settle(&mut w);
    assert_eq!(w.state().spec.layers.len(), 1);
    assert_eq!(w.state().layer, 0);
    w.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
    settle(&mut w);
    assert_eq!(w.state().spec.layers.len(), 2);
    click(&mut w, "Undo");
    assert_eq!(w.state().spec.layers.len(), 1);
    click(&mut w, "Redo");
    assert_eq!(w.state().spec.layers.len(), 2);
}

#[test]
fn clicking_the_chart_selects_and_escape_deselects() {
    let mut w = scatter();
    let at = on_screen(&w, Element::YAxis);
    w.hover_at(at);
    w.step();
    w.drag_at(at);
    w.step();
    drop(&mut w, at);
    assert_eq!(w.state().selected, Some(Element::YAxis));
    w.key_press(egui::Key::Escape);
    settle(&mut w);
    assert_eq!(w.state().selected, None);
}

#[test]
fn an_unsuitable_column_offers_a_way_out() {
    let mut w = open();
    chart_with(&mut w, &[(Channel::X, "species"), (Channel::Y, "body_mass_g")]);
    w.state_mut().spec.layers[0] = Layer::new(Geom::Histogram);
    settle(&mut w);
    assert!(w.state().svg.is_err());
    w.get_by_label("This chart can't be drawn");
    click(&mut w, "Bars (count)");
    assert!(w.state().svg.is_ok());
}

#[test]
fn plot_themes_leave_the_window_dark() {
    let mut w = scatter();
    for name in Theme::presets().iter().map(|t| t.name) {
        click(&mut w, &format!("Style: {name}"));
        assert_eq!(w.state().spec.theme.name, name);
        assert_eq!(w.ctx.theme(), egui::Theme::Dark);
    }
}

#[test]
fn the_code_tab_follows_the_chart_and_can_be_copied() {
    let mut w = open();
    click(&mut w, "Code");
    w.get_by_label("Finish the chart to see its code.");
    chart_with(&mut w, &[(Channel::X, "body_mass_g"), (Channel::Y, "bill_length_mm")]);
    let text = |w: &Window| w.state().code.code().unwrap().text.clone();
    assert!(text(&w).contains("geom_point("), "{}", text(&w));
    assert!(text(&w).contains(&w.state().csv_path()));

    w.state_mut().spec.layers[0] = Layer::new(Geom::Smooth);
    settle(&mut w);
    assert!(text(&w).contains("geom_smooth(") && !text(&w).contains("geom_point("));

    click(&mut w, "Python");
    assert!(text(&w).contains("from plotnine import *"));
    w.state_mut().spec.coord = ggsvg_core::Coord::Polar { theta: ggsvg_core::Theta::X };
    settle(&mut w);
    w.get_by_label("Different in plotnine");
    click(&mut w, "Julia");
    assert!(text(&w).contains("using TidierPlots"));

    w.get_by_label("Copy").click();
    w.step();
    let copied = |c: &egui::OutputCommand| matches!(c, egui::OutputCommand::CopyText(t) if *t == text(&w));
    assert!(w.output().platform_output.commands.iter().any(copied));
    w.step();
    w.get_by_label("Copied");
}

#[test]
fn code_is_forgotten_when_another_file_opens() {
    let mut w = scatter();
    click(&mut w, "Code");
    assert!(w.state().code.code().is_some());
    w.state_mut().load(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/data/two_col.csv"));
    settle(&mut w);
    assert!(w.state().code.code().is_none());
}

/// Writes pictures of the window to `$SHOTS`, for looking at by eye:
/// `SHOTS=/tmp/shots cargo test -p ggsvg-app -- --ignored`
#[test]
#[ignore = "needs a GPU or software renderer"]
fn screenshots() {
    let dir = std::path::PathBuf::from(std::env::var("SHOTS").expect("set SHOTS to a directory"));
    let save = |w: &mut Window, name: &str| w.render().expect("render").save(dir.join(format!("{name}.png"))).unwrap();

    save(&mut window(None, [1240.0, 780.0]), "01-start");
    let mut w = open();
    save(&mut w, "02-setup");
    click(&mut w, "More…");
    save(&mut w, "03-types");

    let mut w = scatter();
    let at = on_screen(&w, Element::YAxis);
    w.hover_at(at);
    settle(&mut w);
    save(&mut w, "04-scatter");
    let (from, to) = (center(&w, "Column: species"), on_screen(&w, Element::Panel));
    drag(&mut w, from, to + egui::vec2(70.0, 0.0));
    save(&mut w, "05-drag");

    let mut w = scatter();
    w.state_mut().spec.layers.push(Layer::new(Geom::Smooth));
    chart_with(&mut w, &[(Channel::Color, "species")]);
    w.state_mut().spec.labels.title = "Bigger penguins have longer bills".into();
    for (name, e) in [
        ("06-layer", Element::Panel),
        ("07-axis", Element::XAxis),
        ("08-legend", Element::Legend),
        ("09-titles", Element::Title),
    ] {
        w.state_mut().layer = 1;
        w.state_mut().select(e);
        settle(&mut w);
        save(&mut w, name);
    }
    w.state_mut().spec.facet = Facet::Wrap { column: "species".into(), ncol: None, scales: Default::default() };
    w.state_mut().spec.theme = Theme::dark();
    w.state_mut().select(Element::Strip);
    settle(&mut w);
    let at = on_screen(&w, Element::Panel);
    w.hover_at(at);
    settle(&mut w);
    save(&mut w, "10-panels-dark");
    w.state_mut().show_data = true;
    settle(&mut w);
    save(&mut w, "11-data");

    w.state_mut().show_data = false;
    w.state_mut().spec.coord = ggsvg_core::Coord::Polar { theta: ggsvg_core::Theta::X };
    w.state_mut().tab = Tab::Code;
    settle(&mut w);
    save(&mut w, "17-code-r");
    click(&mut w, "Python");
    save(&mut w, "18-code-python");

    let mut w = window(Some("mixed.csv"), [900.0, 600.0]);
    save(&mut w, "12-small-setup");
    chart_with(&mut w, &[(Channel::X, "species"), (Channel::Y, "body_mass_g"), (Channel::Fill, "species")]);
    w.state_mut().spec.layers[0] = Layer::new(Geom::Boxplot);
    w.state_mut().select(Element::Panel);
    settle(&mut w);
    save(&mut w, "13-small-boxplot");
    w.state_mut().spec.layers[0] = Layer::new(Geom::Histogram);
    settle(&mut w);
    save(&mut w, "14-error");

    let mut w = window(Some("mixed.csv"), [674.0, 1102.0]);
    save(&mut w, "15-narrow-setup");
    chart_with(&mut w, &[(Channel::X, "bill_length_mm"), (Channel::Y, "body_mass_g")]);
    w.state_mut().select(Element::Panel);
    settle(&mut w);
    save(&mut w, "16-narrow");
    w.state_mut().tab = Tab::Code;
    settle(&mut w);
    click(&mut w, "Julia");
    save(&mut w, "19-narrow-code");
}

#[test]
fn a_narrow_window_still_has_room_for_the_chart() {
    let mut w = window(Some("mixed.csv"), [674.0, 1102.0]);
    chart_with(&mut w, &[(Channel::X, "bill_length_mm"), (Channel::Y, "body_mass_g")]);
    assert!(w.state().chart_rect.width() > 500.0, "{:?}", w.state().chart_rect);
}
