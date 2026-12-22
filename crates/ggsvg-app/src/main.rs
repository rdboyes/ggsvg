mod app;
mod canvas;
mod inspector;
mod pills;
mod sidebar;
mod widgets;
mod preview;

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("ggsvg")
            .with_inner_size([1100.0, 720.0]),
        ..Default::default()
    };
    let initial = std::env::args().nth(1).map(std::path::PathBuf::from);
    eframe::run_native("ggsvg", options, Box::new(move |_cc| Ok(Box::new(app::App::new(initial)))))
}
