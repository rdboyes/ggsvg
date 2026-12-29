// A release build for Windows should not open a console window behind the app.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod code_panel;
mod geom_picker;
mod inspector;
mod layers;
mod pills;
mod preview;
mod sidebar;
mod style;
#[cfg(test)]
mod tests;
mod widgets;
mod words;

fn main() -> eframe::Result {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("ggsvg {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png")).expect("the icon is a PNG");
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("ggsvg")
            .with_app_id("ggsvg")
            .with_icon(icon)
            .with_inner_size([1240.0, 780.0])
            .with_min_inner_size([820.0, 520.0]),
        ..Default::default()
    };
    let initial = std::env::args().nth(1).map(std::path::PathBuf::from);
    eframe::run_native("ggsvg", options, Box::new(move |cc| {
        style::install(&cc.egui_ctx);
        Ok(Box::new(app::App::new(initial)))
    }))
}
