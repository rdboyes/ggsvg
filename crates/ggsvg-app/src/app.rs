use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use eframe::egui;
use eframe::egui::util::undoer::{Settings, Undoer};
use ggsvg_core::{DataFrame, Element, Layout, PlotSpec};

use crate::preview::Rasterizer;
use crate::{canvas, code_panel, inspector, layers, pills, sidebar, style, widgets};

/// Which options the right-hand panel shows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Tab {
    /// The chart as a whole.
    Chart,
    /// The selected element.
    Selection,
    /// The chart as a script.
    Code,
}

/// A message over the chart. Errors stay until dismissed.
struct Toast {
    text: String,
    error: bool,
    /// When it was first shown, in egui's time.
    since: Option<f64>,
}

const TOAST_SECONDS: f64 = 4.0;

/// Below this width there is no room for panels on both sides of the chart.
const NARROW: f32 = 820.0;

pub struct App {
    pub(crate) df: Option<DataFrame>,
    path: Option<PathBuf>,
    pub(crate) spec: PlotSpec,
    /// Rendered SVG for the current spec, or the reason it could not be rendered.
    pub(crate) svg: Result<String, String>,
    /// Where each chart element sits in the rendered SVG.
    pub(crate) layout: Layout,
    pub(crate) texture: Option<egui::TextureHandle>,
    /// Where the chart was last drawn in the window.
    pub(crate) chart_rect: egui::Rect,
    pub(crate) tab: Tab,
    pub(crate) code: code_panel::CodeTab,
    /// Whether the window with the file's rows is open.
    pub(crate) show_data: bool,
    /// The chart element whose options the "Selection" tab shows.
    pub(crate) selected: Option<Element>,
    /// The layer the inspector edits when the plot area is selected.
    pub(crate) layer: usize,
    /// Spec + scale the texture was last rasterized for.
    rendered_for: Option<(PlotSpec, f32)>,
    rasterizer: Rasterizer,
    toast: Option<Toast>,
    undoer: Undoer<PlotSpec>,
    /// Result of a file dialog running on a background thread (`None` = cancelled).
    dialog: Option<Receiver<Option<DialogResult>>>,
}

enum DialogResult {
    Open(PathBuf),
    /// Where to save, and the SVG or code as it was when the dialog was opened.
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

/// Groups quick successive changes, such as dragging a slider, into one step.
fn new_undoer() -> Undoer<PlotSpec> {
    Undoer::with_settings(Settings { stable_time: 0.4, ..Settings::default() })
}

impl App {
    pub fn new(initial: Option<PathBuf>) -> Self {
        let mut app = Self {
            df: None,
            path: None,
            spec: PlotSpec::default(),
            svg: Err("No file is open".into()),
            layout: Layout::default(),
            texture: None,
            chart_rect: egui::Rect::NOTHING,
            selected: None,
            layer: 0,
            rendered_for: None,
            rasterizer: Rasterizer::new(),
            toast: None,
            undoer: new_undoer(),
            tab: Tab::Chart,
            code: Default::default(),
            show_data: false,
            dialog: None,
        };
        if let Some(p) = initial {
            app.load(&p);
        }
        app
    }

    pub(crate) fn load(&mut self, path: &Path) {
        match DataFrame::from_csv_path(path) {
            Ok(df) => {
                // Columns are assigned by the user (by dragging pills); none from the previous file apply.
                self.spec.aes = ggsvg_core::Aes::default();
                self.spec.facet = ggsvg_core::Facet::None;
                for l in &mut self.spec.layers {
                    l.aes = Default::default();
                }
                self.df = Some(df);
                self.path = Some(path.to_owned());
                self.selected = None;
                self.rendered_for = None;
                self.code.clear();
                self.toast = None;
                // Undoing into another file's columns would make no sense.
                self.undoer = new_undoer();
            }
            Err(e) => self.notify(format!("Couldn't open {}: {e}", file_name(path)), true),
        }
    }

    pub(crate) fn notify(&mut self, text: String, error: bool) {
        self.toast = Some(Toast { text, error, since: None });
    }

    /// Selects a part of the chart and shows its options.
    pub(crate) fn select(&mut self, element: Element) {
        self.selected = Some(element);
        self.tab = Tab::Selection;
    }

    fn undo(&mut self) {
        if let Some(spec) = self.undoer.undo(&self.spec).cloned() {
            self.restore(spec);
        }
    }

    fn redo(&mut self) {
        if let Some(spec) = self.undoer.redo(&self.spec).cloned() {
            self.restore(spec);
        }
    }

    /// Puts back an earlier spec, dropping a selection it doesn't have.
    fn restore(&mut self, spec: PlotSpec) {
        self.spec = spec;
        self.layer = self.layer.min(self.spec.layers.len().saturating_sub(1));
        if self.selected == Some(Element::Strip) && self.spec.facet.columns().is_empty() {
            self.selected = None;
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
        if let Ok(svg) = &self.svg {
            self.save_dialog(ctx, "SVG", "svg", svg.clone());
        }
    }

    pub(crate) fn dialog_open(&self) -> bool {
        self.dialog.is_some()
    }

    /// Where the data is, for use in a script.
    pub(crate) fn csv_path(&self) -> String {
        let Some(path) = &self.path else { return "data.csv".into() };
        std::path::absolute(path).as_ref().unwrap_or(path).to_string_lossy().into_owned()
    }

    /// Asks where to save `text`.
    pub(crate) fn save_dialog(&mut self, ctx: &egui::Context, kind: &str, extension: &str, text: String) {
        if self.dialog_open() {
            return;
        }
        let stem = self.path.as_ref().and_then(|p| p.file_stem()).map_or("plot".into(), |s| s.to_string_lossy().into_owned());
        let dialog = rfd::AsyncFileDialog::new().add_filter(kind, &[extension]).set_file_name(format!("{stem}.{extension}"));
        self.dialog = Some(spawn_dialog(ctx, async move {
            dialog.save_file().await.map(|f| DialogResult::Export(f.path().to_owned(), text))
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
            Some(DialogResult::Export(p, text)) => {
                match std::fs::write(&p, text) {
                    Ok(()) => self.notify(format!("Saved {}", p.display()), false),
                    Err(e) => self.notify(format!("Couldn't save {}: {e}", p.display()), true),
                }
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

    fn can_export(&self) -> bool {
        self.dialog.is_none() && self.df.is_some() && self.svg.is_ok()
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        ui.horizontal(|ui| {
            if ui.add_enabled(self.dialog.is_none(), egui::Button::new("Open…")).on_hover_text("Open a CSV file (Ctrl+O)").clicked() {
                self.open_dialog(&ctx);
            }
            let Some(rows) = self.df.as_ref().map(|df| df.nrows()) else { return };
            ui.separator();
            if ui.add_enabled(self.undoer.has_undo(&self.spec), egui::Button::new("Undo")).on_hover_text("Ctrl+Z").clicked() {
                self.undo();
            }
            if ui.add_enabled(self.undoer.has_redo(&self.spec), egui::Button::new("Redo")).on_hover_text("Ctrl+Shift+Z").clicked() {
                self.redo();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let export = ui.add_enabled(self.can_export(), style::primary_button("Export SVG"));
                let export = export.on_hover_text("Ctrl+S").on_disabled_hover_text("Finish the chart first");
                if export.clicked() {
                    self.export_dialog(&ctx);
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.separator();
                    if let Some(path) = &self.path {
                        ui.add(egui::Label::new(style::bold(file_name(path))).truncate()).on_hover_text(path.display().to_string());
                    }
                    ui.weak(format!("{rows} rows"));
                });
            });
        });
    }

    fn data_panel(&mut self, ui: &mut egui::Ui) {
        pills::show(ui, self);
        ui.add_space(6.0);
        ui.separator();
        layers::show(ui, self);
    }

    fn options(&mut self, ui: &mut egui::Ui) {
        ui.columns(3, |ui| {
            for (ui, (tab, name)) in ui.iter_mut().zip([(Tab::Chart, "Chart"), (Tab::Selection, "Selection"), (Tab::Code, "Code")]) {
                let selected = self.tab == tab;
                let text = style::bold(name).color(if selected { egui::Color32::WHITE } else { style::WEAK });
                let button = egui::Button::new(text).fill(if selected { style::RAISED_HOVER } else { style::PANEL });
                if ui.add_sized([ui.available_width(), 28.0], button).clicked() {
                    self.tab = tab;
                }
            }
        });
        ui.add_space(4.0);
        if self.tab == Tab::Code {
            // The code scrolls by itself, in both directions.
            return code_panel::show(ui, self);
        }
        // Each tab keeps its own scroll position.
        egui::ScrollArea::vertical().id_salt(self.tab as usize).auto_shrink(false).show(ui, |ui| match self.tab {
            Tab::Chart => sidebar::show(ui, self),
            Tab::Selection | Tab::Code => inspector::show(ui, self),
        });
    }

    fn show_toast(&mut self, ctx: &egui::Context) {
        let Some(toast) = &mut self.toast else { return };
        let now = ctx.input(|i| i.time);
        let left = TOAST_SECONDS - (now - *toast.since.get_or_insert(now));
        let mut close = !toast.error && left <= 0.0;
        if !toast.error {
            ctx.request_repaint_after_secs(left.max(0.0) as f32);
        }
        egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_BOTTOM, [0.0, -24.0]).order(egui::Order::Foreground).show(ctx, |ui| {
            let color = if toast.error { style::ERROR } else { style::BORDER };
            style::card().fill(style::RAISED).stroke(egui::Stroke::new(1.0, color)).inner_margin(egui::Margin::symmetric(14, 9)).show(ui, |ui| {
                ui.set_max_width(560.0);
                ui.horizontal(|ui| {
                    ui.label(&toast.text);
                    if ui.add(egui::Button::new("×").frame(false)).on_hover_text("Dismiss").clicked() {
                        close = true;
                    }
                });
            });
        });
        if close {
            self.toast = None;
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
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
        if export && self.can_export() {
            self.export_dialog(&ctx);
        }
        // Text fields have their own undo, and use Escape to leave the field.
        if !ctx.text_edit_focused() {
            let shift = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
            let (redo, undo) = ctx.input_mut(|i| {
                // Ctrl+Shift+Z first, as Ctrl+Z would match it too.
                let redo = i.consume_key(shift, egui::Key::Z) || i.consume_key(egui::Modifiers::COMMAND, egui::Key::Y);
                (redo, i.consume_key(egui::Modifiers::COMMAND, egui::Key::Z))
            });
            if redo {
                self.redo();
            } else if undo {
                self.undo();
            }
            if !egui::Popup::is_any_open(&ctx) && ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
                self.selected = None;
            }
        }

        let panel = egui::Frame::new().fill(style::PANEL).inner_margin(egui::Margin::same(12));
        egui::Panel::top("toolbar").frame(panel.inner_margin(egui::Margin::symmetric(12, 8))).show(ui, |ui| self.toolbar(ui));
        let workspace = egui::CentralPanel::default().frame(egui::Frame::new().fill(style::WORKSPACE).inner_margin(egui::Margin::same(24)));
        if self.df.is_none() {
            if workspace.show(ui, canvas::start).inner {
                self.open_dialog(&ctx);
            }
            self.show_toast(&ctx);
            return;
        }
        // A tiling window manager can make the window narrower than its minimum; there, the panels
        // go side by side under the chart.
        let size = ui.available_size();
        if size.x < NARROW {
            egui::Panel::bottom("panels").frame(egui::Frame::new()).resizable(true).default_size(size.y * 0.5).show(ui, |ui| {
                egui::Panel::left("data-narrow").frame(panel).exact_size((size.x * 0.4).min(230.0)).show(ui, |ui| self.data_panel(ui));
                egui::CentralPanel::default().frame(panel).show(ui, |ui| self.options(ui));
            });
        } else {
            egui::Panel::left("data").frame(panel).default_size(230.0).size_range(190.0..=360.0).show(ui, |ui| self.data_panel(ui));
            egui::Panel::right("options").frame(panel).default_size(304.0).size_range(290.0..=640.0).show(ui, |ui| self.options(ui));
        }

        workspace.show(ui, |ui| {
            // Rasterize at the size the preview is shown at, in physical pixels.
            let avail = ui.available_size();
            let fit = (avail.x / self.spec.width as f32).min(avail.y / self.spec.height as f32).clamp(0.05, 1.0);
            let scale = ((fit * ctx.pixels_per_point()) * 20.0).round() / 20.0;
            self.refresh(&ctx, scale.max(0.05));
            canvas::show(ui, self, fit);
        });

        if let Some(df) = &self.df {
            egui::Window::new("Data")
                .open(&mut self.show_data)
                .collapsible(false)
                .default_pos([254.0, 66.0])
                .default_size([560.0, 380.0])
                .show(&ctx, |ui| widgets::data_table(ui, df));
        }
        self.show_toast(&ctx);

        self.undoer.feed_state(ctx.input(|i| i.time), &self.spec);
        if self.undoer.is_in_flux() {
            // Come back to record the change even if nothing else happens.
            ctx.request_repaint_after_secs(0.45);
        }
    }
}
