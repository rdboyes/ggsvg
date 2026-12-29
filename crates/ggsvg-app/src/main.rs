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
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("ggsvg")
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
