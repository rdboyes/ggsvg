use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui;
use ggsvg_core::{Channel, DataFrame, Geom, PlotSpec, Theme};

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
            texture: None,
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
        let numeric: Vec<String> = self.df.iter().flat_map(|df| df.numeric_column_names()).map(str::to_owned).collect();
        let all: Vec<String> = self.df.iter().flat_map(|df| df.column_names()).map(str::to_owned).collect();
        let text: Vec<String> = all.iter().filter(|c| !numeric.contains(c)).cloned().collect();

        ui.heading("Chart");
        let (geom, theme) = (&mut self.spec.geom, &mut self.spec.theme);
        egui::Grid::new("chart").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label("type");
            egui::ComboBox::from_id_salt("geom").selected_text(geom.name()).width(160.0).show_ui(ui, |ui| {
                for g in Geom::ALL {
                    ui.selectable_value(geom, g, g.name());
                }
            });
            ui.end_row();
            ui.label("theme");
            egui::ComboBox::from_id_salt("theme").selected_text(theme.name).width(160.0).show_ui(ui, |ui| {
                for preset in Theme::presets() {
                    let selected = preset.name == theme.name;
                    if ui.selectable_label(selected, preset.name).clicked() && !selected {
                        // Match the window's own look to the plot's background.
                        ui.ctx().set_theme(if preset.dark { egui::Theme::Dark } else { egui::Theme::Light });
                        *theme = preset;
                    }
                }
            });
            ui.end_row();
            match geom {
                Geom::Line => {
                    ui.label("line width");
                    ui.add(egui::Slider::new(&mut self.spec.constants.line_width, 0.5..=8.0).suffix(" px").fixed_decimals(1));
                    ui.end_row();
                }
                Geom::Histogram => {
                    ui.label("bins");
                    ui.add(egui::Slider::new(&mut self.spec.constants.bins, 2..=100));
                    ui.end_row();
                }
                Geom::Point => {}
            }
        });
        let geom = self.spec.geom;

        ui.add_space(8.0);
        ui.heading("Mapping");
        egui::Grid::new("mapping").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            column_combo(ui, "x", true, &mut self.spec.aes.x, &numeric);
            column_combo(ui, "y", geom.uses(Channel::Y), &mut self.spec.aes.y, &numeric);
        });

        ui.add_space(8.0);
        ui.heading("Aesthetics");
        let theme_mark = self.spec.theme.mark.clone();
        let (aes, k) = (&mut self.spec.aes, &mut self.spec.constants);
        egui::Grid::new("aesthetics").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            let color_columns = if geom == Geom::Histogram { &text } else { &all };
            aesthetic_combo(ui, "color", true, &mut aes.color, color_columns, |ui| {
                let current = k.color.as_deref().unwrap_or(&theme_mark);
                let mut rgb = ggsvg_core::color::Rgb::parse(current).map_or([0, 0, 0], |c| [c.0, c.1, c.2]);
                if egui::color_picker::color_edit_button_srgb(ui, &mut rgb).changed() {
                    k.color = Some(ggsvg_core::color::Rgb(rgb[0], rgb[1], rgb[2]).hex());
                }
                if k.color.is_some() && ui.small_button("theme").on_hover_text("Use the theme's color").clicked() {
                    k.color = None;
                }
            });
            aesthetic_combo(ui, "alpha", geom.uses(Channel::Alpha), &mut aes.alpha, &numeric, |ui| {
                ui.add(egui::Slider::new(&mut k.alpha, 0.05..=1.0).fixed_decimals(2));
            });
            if geom == Geom::Point {
                aesthetic_combo(ui, "size", true, &mut aes.size, &numeric, |ui| {
                    ui.add(egui::Slider::new(&mut k.size, 0.5..=12.0).suffix(" px").fixed_decimals(1));
                });
            }
        });

        ui.add_space(8.0);
        ui.heading("Labels");
        egui::Grid::new("labels").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label("Title");
            ui.text_edit_singleline(&mut self.spec.title);
            ui.end_row();
            label_override(ui, "x label", &mut self.spec.x_label, self.spec.aes.x.as_deref());
            let y_default = if geom.uses(Channel::Y) { self.spec.aes.y.as_deref() } else { Some("count") };
            label_override(ui, "y label", &mut self.spec.y_label, y_default);
        });

        ui.add_space(8.0);
        ui.heading("Canvas");
        egui::Grid::new("canvas").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
            ui.label("Width");
            ui.add(egui::DragValue::new(&mut self.spec.width).range(200.0..=3000.0).suffix(" px"));
            ui.end_row();
            ui.label("Height");
            ui.add(egui::DragValue::new(&mut self.spec.height).range(150.0..=3000.0).suffix(" px"));
            ui.end_row();
        });

        if let Some(df) = &self.df {
            ui.add_space(8.0);
            egui::CollapsingHeader::new(format!("Data ({} rows)", df.nrows())).show(ui, |ui| data_table(ui, df));
        }
    }

    fn preview(&mut self, ui: &mut egui::Ui, fit: f32) {
        match (&self.svg, &self.texture) {
            (Ok(_), Some(tex)) => {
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
        egui::Panel::left("controls").default_size(260.0).show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.controls(ui));
        });

        egui::CentralPanel::default_margins().show(ui, |ui| {
            // Rasterize at the size the preview is shown at, in physical pixels.
            let avail = ui.available_size();
            let fit = (avail.x / self.spec.width as f32).min(avail.y / self.spec.height as f32).min(1.0);
            let scale = ((fit * ctx.pixels_per_point()) * 20.0).round() / 20.0;
            self.refresh(&ctx, scale.max(0.05));
            self.preview(ui, fit);
        });
    }
}

/// A row with a ComboBox choosing one of `columns` (or none), greyed out when `enabled` is false.
fn column_combo(ui: &mut egui::Ui, label: &str, enabled: bool, value: &mut Option<String>, columns: &[String]) {
    ui.label(label);
    ui.add_enabled_ui(enabled, |ui| {
        egui::ComboBox::from_id_salt(label)
            .selected_text(value.as_deref().unwrap_or("—"))
            .width(160.0)
            .show_ui(ui, |ui| {
                ui.selectable_value(value, None, "—");
                for c in columns {
                    ui.selectable_value(value, Some(c.clone()), c);
                }
            })
    })
    .response
    .on_disabled_hover_text("Not used by this chart type");
    ui.end_row();
}

/// A text field whose empty state means "use the column name", shown as the hint.
fn label_override(ui: &mut egui::Ui, label: &str, value: &mut Option<String>, default: Option<&str>) {
    ui.label(label);
    let mut text = value.clone().unwrap_or_default();
    let edit = egui::TextEdit::singleline(&mut text).hint_text(default.unwrap_or(""));
    if ui.add(edit).changed() {
        *value = (!text.is_empty()).then_some(text);
    }
    ui.end_row();
}

const PREVIEW_ROWS: usize = 20;

fn data_table(ui: &mut egui::Ui, df: &DataFrame) {
    egui::ScrollArea::horizontal().show(ui, |ui| {
        egui::Grid::new("data").striped(true).show(ui, |ui| {
            for c in &df.columns {
                ui.strong(&c.name).on_hover_text(if c.is_numeric() { "numeric" } else { "text" });
            }
            ui.end_row();
            for i in 0..df.nrows().min(PREVIEW_ROWS) {
                for c in &df.columns {
                    ui.label(c.cell(i));
                }
                ui.end_row();
            }
        });
    });
    if df.nrows() > PREVIEW_ROWS {
        ui.weak(format!("… {} more rows", df.nrows() - PREVIEW_ROWS));
    }
}

/// A row choosing a column for an aesthetic, or "constant" with `constant_ui` to set its value.
fn aesthetic_combo(
    ui: &mut egui::Ui,
    label: &str,
    mappable: bool,
    value: &mut Option<String>,
    columns: &[String],
    constant_ui: impl FnOnce(&mut egui::Ui),
) {
    ui.label(label);
    ui.vertical(|ui| {
        let shown = if mappable { value.clone().unwrap_or_else(|| "constant".into()) } else { "constant".into() };
        ui.add_enabled_ui(mappable, |ui| {
            egui::ComboBox::from_id_salt(label).selected_text(shown).width(160.0).show_ui(ui, |ui| {
                ui.selectable_value(value, None, "constant");
                for c in columns {
                    ui.selectable_value(value, Some(c.clone()), c);
                }
            })
        })
        .response
        .on_disabled_hover_text("Not used by this chart type");
        if value.is_none() || !mappable {
            ui.horizontal(constant_ui);
        }
    });
    ui.end_row();
}
