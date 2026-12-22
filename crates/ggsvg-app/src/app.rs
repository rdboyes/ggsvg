use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui;
use ggsvg_core::{DataFrame, Element, Layout, PlotSpec};

use crate::preview::Rasterizer;
use crate::{canvas, inspector, pills, sidebar};

pub struct App {
    pub(crate) df: Option<DataFrame>,
    path: Option<PathBuf>,
    pub(crate) spec: PlotSpec,
    /// Rendered SVG for the current spec, or the reason it could not be rendered.
    pub(crate) svg: Result<String, String>,
    /// Where each chart element sits in the rendered SVG.
    pub(crate) layout: Layout,
    pub(crate) texture: Option<egui::TextureHandle>,
    /// The chart element whose options the right-hand inspector shows.
    pub(crate) selected: Option<Element>,
    /// Spec + scale the texture was last rasterized for.
    rendered_for: Option<(PlotSpec, f32)>,
    rasterizer: Rasterizer,
    status: String,
    /// Result of a file dialog running on a background thread (`None` = cancelled).
    dialog: Option<Receiver<Option<DialogResult>>>,
}

enum DialogResult {
    Open(PathBuf),
    /// Where to save, and the SVG as it was when the dialog was opened.
    Export(PathBuf, String),
}

/// Runs a file dialog off the UI thread, so the window keeps answering the
/// compositor (a blocking dialog makes it look frozen), and wakes the UI when done.
fn spawn_dialog<F>(ctx: &egui::Context, run: F) -> Receiver<Option<DialogResult>>
where
    F: Future<Output = Option<DialogResult>> + Send + 'static,
{
    let (tx, rx) = std::sync::mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || {
        let _ = tx.send(pollster::block_on(run));
        ctx.request_repaint();
    });
    rx
}

impl App {
    pub fn new(initial: Option<PathBuf>) -> Self {
        let mut app = Self {
            df: None,
            path: None,
            spec: PlotSpec::default(),
            svg: Err("Open a CSV file to start (File → Open CSV…)".into()),
            layout: Layout::default(),
            texture: None,
            selected: None,
            rendered_for: None,
            rasterizer: Rasterizer::new(),
            status: String::new(),
            dialog: None,
        };
        if let Some(p) = initial {
            app.load(&p);
        }
        app
    }

    fn load(&mut self, path: &Path) {
        match DataFrame::from_csv_path(path) {
            Ok(df) => {
                let numeric: Vec<String> = df.numeric_column_names().map(str::to_owned).collect();
                // Column names from the previous file no longer apply.
                self.spec.aes = ggsvg_core::Aes {
                    x: numeric.first().cloned(),
                    y: numeric.get(1).cloned(),
                    ..Default::default()
                };
                self.status = format!("Loaded {} ({} rows, {} columns)", path.display(), df.nrows(), df.columns.len());
                if numeric.len() < 2 {
                    self.status = format!("{} needs at least two numeric columns", path.display());
                }
                self.df = Some(df);
                self.path = Some(path.to_owned());
                self.selected = None;
                self.rendered_for = None;
            }
            Err(e) => self.status = format!("Could not load {}: {e}", path.display()),
        }
    }

    fn open_dialog(&mut self, ctx: &egui::Context) {
        if self.dialog.is_some() {
            return;
        }
        let dialog = rfd::AsyncFileDialog::new().add_filter("CSV", &["csv", "tsv", "txt"]);
        self.dialog = Some(spawn_dialog(ctx, async move {
            dialog.pick_file().await.map(|f| DialogResult::Open(f.path().to_owned()))
        }));
    }

    fn export_dialog(&mut self, ctx: &egui::Context) {
        let Ok(svg) = &self.svg else { return };
        if self.dialog.is_some() {
            return;
        }
        let svg = svg.clone();
        let stem = self.path.as_ref().and_then(|p| p.file_stem()).map_or("plot".into(), |s| s.to_string_lossy().into_owned());
        let dialog = rfd::AsyncFileDialog::new().add_filter("SVG", &["svg"]).set_file_name(format!("{stem}.svg"));
        self.dialog = Some(spawn_dialog(ctx, async move {
            dialog.save_file().await.map(|f| DialogResult::Export(f.path().to_owned(), svg))
        }));
    }

    /// Acts on a finished file dialog, if any.
    fn poll_dialog(&mut self) {
        let Some(rx) = &self.dialog else { return };
        let result = match rx.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(r) => r,
            Err(TryRecvError::Disconnected) => None,
        };
        self.dialog = None;
        match result {
            Some(DialogResult::Open(p)) => self.load(&p),
            Some(DialogResult::Export(p, svg)) => {
                self.status = match std::fs::write(&p, svg) {
                    Ok(()) => format!("Exported {}", p.display()),
                    Err(e) => format!("Could not write {}: {e}", p.display()),
                };
            }
            None => {}
        }
    }

    /// Re-renders the SVG and preview texture when the spec or display scale changed.
    fn refresh(&mut self, ctx: &egui::Context, scale: f32) {
        if self.rendered_for.as_ref().is_some_and(|(s, k)| *s == self.spec && *k == scale) {
            return;
        }
        self.rendered_for = Some((self.spec.clone(), scale));
        let Some(df) = &self.df else { return };
        match ggsvg_core::render_with_layout(&self.spec, df) {
            Ok((svg, layout)) => {
                self.svg = Ok(svg);
                self.layout = layout;
            }
            Err(e) => {
                self.svg = Err(e.to_string());
                self.layout = Layout::default();
            }
        }
        self.texture = match &self.svg {
            Ok(svg) => match self.rasterizer.rasterize(svg, scale) {
                Ok(img) => Some(ctx.load_texture("plot", img, egui::TextureOptions::LINEAR)),
                Err(e) => {
                    self.svg = Err(format!("preview failed: {e}"));
                    None
                }
            },
            Err(_) => None,
        };
    }

}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.poll_dialog();

        let dropped: Option<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).find(|p| !p.as_os_str().is_empty()));
        if let Some(p) = dropped {
            self.load(&p);
        }
        let (open, export) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::O),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::S),
            )
        });
        if open {
            self.open_dialog(&ctx);
        }
        if export {
            self.export_dialog(&ctx);
        }

        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    let idle = self.dialog.is_none();
                    if ui.add_enabled(idle, egui::Button::new("Open CSV…  (Ctrl+O)")).clicked() {
                        self.open_dialog(&ctx);
                    }
                    if ui.add_enabled(idle && self.svg.is_ok(), egui::Button::new("Export SVG…  (Ctrl+S)")).clicked() {
                        self.export_dialog(&ctx);
                    }
                    ui.separator();
                    if ui.button("Quit").clicked() {
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
            });
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.label(&self.status);
        });
        egui::Panel::top("pills").show(ui, |ui| {
            ui.add_space(4.0);
            pills::show(ui, self);
            ui.add_space(2.0);
        });
        egui::Panel::left("overall").default_size(230.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| sidebar::show(ui, self));
        });
        egui::Panel::right("inspector").default_size(270.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| inspector::show(ui, self));
        });

        egui::CentralPanel::default_margins().show(ui, |ui| {
            // Rasterize at the size the preview is shown at, in physical pixels.
            let avail = ui.available_size();
            let fit = (avail.x / self.spec.width as f32).min(avail.y / self.spec.height as f32).min(1.0);
            let scale = ((fit * ctx.pixels_per_point()) * 20.0).round() / 20.0;
            self.refresh(&ctx, scale.max(0.05));
            canvas::show(ui, self, fit);
        });
    }
}
