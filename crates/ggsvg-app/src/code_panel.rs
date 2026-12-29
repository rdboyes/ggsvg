//! The "Code" tab: the chart as an R, Python or Julia script.

use eframe::egui::{self, text::LayoutJob};
use ggsvg_core::PlotSpec;
use ggsvg_core::code::{self, Code, Language};

use crate::app::App;
use crate::{style, widgets};

/// The code for a chart, kept until the chart or the language changes.
#[derive(Default)]
pub struct CodeTab {
    pub language: Language,
    made: Option<(PlotSpec, Language, Result<Code, String>)>,
}

impl CodeTab {
    /// Forgets the code, as it is for another file.
    pub fn clear(&mut self) {
        self.made = None;
    }

    pub fn code(&self) -> Option<&Code> {
        self.made.as_ref().and_then(|(_, _, code)| code.as_ref().ok())
    }
}

fn update(app: &mut App) {
    let language = app.code.language;
    if app.code.made.as_ref().is_some_and(|(s, l, _)| *s == app.spec && *l == language) {
        return;
    }
    let Some(df) = &app.df else { return };
    let code = code::generate(&app.spec, df, &app.csv_path(), language).map_err(|e| e.to_string());
    app.code.made = Some((app.spec.clone(), language, code));
}

pub fn show(ui: &mut egui::Ui, app: &mut App) {
    widgets::chips(ui, &mut app.code.language, &Language::ALL, |l| {
        (
            l.name(),
            match l {
                Language::R => "ggplot2",
                Language::Python => "plotnine",
                Language::Julia => "TidierPlots 1.1 or later",
            },
        )
    });
    update(app);
    let Some(Code { text, notes }) = app.code.code().cloned() else {
        ui.add_space(8.0);
        ui.label("Finish the chart to see its code.");
        if let Some((_, _, Err(e))) = &app.code.made {
            widgets::note(ui, e);
        }
        return;
    };
    ui.horizontal(|ui| {
        if ui.button("Copy").on_hover_text("Copy the code to the clipboard").clicked() {
            ui.ctx().copy_text(text.clone());
            app.notify("Copied".into(), false);
        }
        let name = format!("Save .{}…", app.code.language.extension());
        if ui.add_enabled(!app.dialog_open(), egui::Button::new(name)).clicked() {
            let language = app.code.language;
            app.save_dialog(ui.ctx(), language.name(), language.extension(), text.clone());
        }
    });
    if !notes.is_empty() {
        let frame = style::card().stroke(egui::Stroke::new(1.0, style::WARN)).inner_margin(egui::Margin::same(10)).corner_radius(8.0);
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(style::bold(format!("Different in {}", app.code.language.library())).color(style::WARN));
            for n in &notes {
                ui.label(n);
            }
        });
    }
    egui::Frame::new().fill(style::WORKSPACE).corner_radius(8.0).inner_margin(egui::Margin::same(10)).show(ui, |ui| {
        egui::ScrollArea::both().id_salt("code").auto_shrink(false).show(ui, |ui| {
            ui.add(egui::Label::new(highlight(&text)).selectable(true).extend());
        });
    });
}

/// Colors comments and strings, which look the same in all three languages.
fn highlight(code: &str) -> LayoutJob {
    let font = egui::FontId::monospace(12.0);
    let mut job = LayoutJob::default();
    let mut add = |text: &str, color| job.append(text, 0.0, egui::TextFormat::simple(font.clone(), color));
    let mut rest = code;
    while !rest.is_empty() {
        let (len, color) = match rest.as_bytes()[0] {
            b'#' => (rest.find('\n').unwrap_or(rest.len()), style::WEAK),
            b'"' => (string_len(rest), style::NUMERIC),
            _ => (rest.find(['#', '"']).unwrap_or(rest.len()), style::TEXT),
        };
        add(&rest[..len], color);
        rest = &rest[len..];
    }
    job
}

/// Length of the string that `s` starts with, including its quotes.
fn string_len(s: &str) -> usize {
    let mut escaped = false;
    for (i, b) in s.bytes().enumerate().skip(1) {
        match b {
            _ if escaped => escaped = false,
            b'\\' => escaped = true,
            b'"' => return i + 1,
            _ => {}
        }
    }
    s.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_and_comments_are_colored() {
        let job = highlight("f(\"a \\\"# b\") # it's \"x\"\ny");
        let parts: Vec<_> = job.sections.iter().map(|s| (&job.text[s.byte_range.start.0..s.byte_range.end.0], s.format.color)).collect();
        assert_eq!(
            parts,
            [
                ("f(", style::TEXT),
                ("\"a \\\"# b\"", style::NUMERIC),
                (") ", style::TEXT),
                ("# it's \"x\"", style::WEAK),
                ("\ny", style::TEXT)
            ]
        );
        assert_eq!(highlight("\"open").sections.len(), 1);
    }
}
