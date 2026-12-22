use std::path::{Path, PathBuf};

use eframe::egui;
use ggsvg_core::{DataFrame, PlotSpec};

use crate::preview::Rasterizer;

pub struct App {
    df: Option<DataFrame>,
    path: Option<PathBuf>,
    spec: PlotSpec,
    /// Rendered SVG for the current spec, or the reason it could not be rendered.
    svg: Result<String, String>,
    texture: Option<egui::TextureHandle>,
    /// Spec + scale the texture was last rasterized for.
    rendered_for: Option<(PlotSpec, f32)>,
    rasterizer: Rasterizer,
    status: String,
}

impl App {
    pub fn new(initial: Option<PathBuf>) -> Self {
        let mut app = Self {
            df: None,
            path: None,
            spec: PlotSpec::default(),
            svg: Err("Open a CSV file to start (File → Open CSV…)".into()),
            texture: None,
            rendered_for: None,
            rasterizer: Rasterizer::new(),
            status: String::new(),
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
                self.spec.aes.x = numeric.first().cloned();
                self.spec.aes.y = numeric.get(1).cloned();
                self.status = format!("Loaded {} ({} rows, {} columns)", path.display(), df.nrows(), df.columns.len());
                if numeric.len() < 2 {
                    self.status = format!("{} needs at least two numeric columns", path.display());
                }
                self.df = Some(df);
                self.path = Some(path.to_owned());
                self.rendered_for = None;
            }
            Err(e) => self.status = format!("Could not load {}: {e}", path.display()),
        }
    }

    fn open_dialog(&mut self) {
        if let Some(p) = rfd::FileDialog::new().add_filter("CSV", &["csv", "tsv", "txt"]).pick_file() {
            self.load(&p);
        }
    }

    fn export_dialog(&mut self) {
        let Ok(svg) = &self.svg else { return };
        let stem = self.path.as_ref().and_then(|p| p.file_stem()).map_or("plot".into(), |s| s.to_string_lossy().into_owned());
        let Some(p) = rfd::FileDialog::new().add_filter("SVG", &["svg"]).set_file_name(format!("{stem}.svg")).save_file() else {
            return;
        };
        self.status = match std::fs::write(&p, svg) {
            Ok(()) => format!("Exported {}", p.display()),
            Err(e) => format!("Could not write {}: {e}", p.display()),
        };
    }

    /// Re-renders the SVG and preview texture when the spec or display scale changed.
    fn refresh(&mut self, ctx: &egui::Context, scale: f32) {
        if self.rendered_for.as_ref().is_some_and(|(s, k)| *s == self.spec && *k == scale) {
            return;
        }
        self.rendered_for = Some((self.spec.clone(), scale));
        let Some(df) = &self.df else { return };
        self.svg = ggsvg_core::render(&self.spec, df).map_err(|e| e.to_string());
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

    fn controls(&mut self, ui: &mut egui::Ui) {
        ui.heading("Plot");
        egui::Grid::new("controls").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label("Title");
            ui.text_edit_singleline(&mut self.spec.title);
            ui.end_row();
            ui.label("Width");
            ui.add(egui::DragValue::new(&mut self.spec.width).range(200.0..=3000.0).suffix(" px"));
            ui.end_row();
            ui.label("Height");
            ui.add(egui::DragValue::new(&mut self.spec.height).range(150.0..=3000.0).suffix(" px"));
            ui.end_row();
        });
    }

    fn preview(&mut self, ui: &mut egui::Ui) {
        let avail = ui.available_size();
        match (&self.svg, &self.texture) {
            (Ok(_), Some(tex)) => {
                let fit = (avail.x / self.spec.width as f32).min(avail.y / self.spec.height as f32).min(1.0);
                let size = egui::vec2(self.spec.width as f32, self.spec.height as f32) * fit;
                ui.centered_and_justified(|ui| ui.add(egui::Image::new(tex).fit_to_exact_size(size)));
            }
            (Err(msg), _) => {
                ui.centered_and_justified(|ui| ui.label(msg.as_str()));
            }
            _ => {}
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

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
            self.open_dialog();
        }
        if export {
            self.export_dialog();
        }

        egui::Panel::top("menu").show(ui, |ui| {
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("Open CSV…  (Ctrl+O)").clicked() {
                        self.open_dialog();
                    }
                    if ui.add_enabled(self.svg.is_ok(), egui::Button::new("Export SVG…  (Ctrl+S)")).clicked() {
                        self.export_dialog();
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
        egui::Panel::left("controls").default_size(260.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui));
        });

        // Rasterize at screen resolution, never larger than needed to fill the panel.
        let scale = ctx.pixels_per_point();
        self.refresh(&ctx, scale);
        egui::CentralPanel::default_margins().show(ui, |ui| self.preview(ui));
    }
}
