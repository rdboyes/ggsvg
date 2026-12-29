//! The app's own look: a dark "studio" around the chart. Plot themes never affect it.

use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, RichText, Stroke, TextStyle};

/// Behind the chart.
pub const WORKSPACE: Color32 = Color32::from_rgb(0x12, 0x13, 0x16);
pub const PANEL: Color32 = Color32::from_rgb(0x1c, 0x1d, 0x21);
/// Controls and cards.
pub const RAISED: Color32 = Color32::from_rgb(0x29, 0x2b, 0x31);
pub const RAISED_HOVER: Color32 = Color32::from_rgb(0x35, 0x38, 0x40);
pub const BORDER: Color32 = Color32::from_rgb(0x36, 0x39, 0x41);
pub const TEXT: Color32 = Color32::from_rgb(0xdd, 0xdf, 0xe4);
pub const WEAK: Color32 = Color32::from_rgb(0x9a, 0x9f, 0xaa);
pub const ACCENT: Color32 = Color32::from_rgb(0x6a, 0x9b, 0xff);
/// Fill for selected things, dark enough for light text.
pub const ACCENT_BG: Color32 = Color32::from_rgb(0x2a, 0x40, 0x73);
/// Fill of the one primary button.
const PRIMARY: Color32 = Color32::from_rgb(0x36, 0x66, 0xd6);
/// Numeric and text columns.
pub const NUMERIC: Color32 = Color32::from_rgb(0x6f, 0xcb, 0xb4);
pub const CATEGORY: Color32 = Color32::from_rgb(0xe6, 0xad, 0x6b);
pub const WARN: Color32 = Color32::from_rgb(0xec, 0xbb, 0x55);
pub const ERROR: Color32 = Color32::from_rgb(0xf4, 0x7c, 0x76);

const SEMIBOLD: &str = "semibold";

fn semibold() -> FontFamily {
    FontFamily::Name(SEMIBOLD.into())
}

pub fn semibold_font(size: f32) -> FontId {
    FontId::new(size, semibold())
}

pub fn bold(text: impl Into<String>) -> RichText {
    RichText::new(text).family(semibold())
}

/// The color that tells numeric columns from text ones.
pub fn column_color(numeric: bool) -> Color32 {
    if numeric { NUMERIC } else { CATEGORY }
}

/// A filled button for the main action on screen.
pub fn primary_button(text: &str) -> egui::Button<'static> {
    egui::Button::new(bold(text).color(Color32::WHITE)).fill(PRIMARY).stroke(Stroke::NONE)
}

/// Frame for messages and pickers floating on the workspace.
pub fn card() -> egui::Frame {
    egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, BORDER)).corner_radius(10.0).inner_margin(Margin::same(16))
}

pub fn install(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    fonts.font_data.insert("inter".into(), Arc::new(FontData::from_static(include_bytes!("../assets/Inter-Regular.ttf"))));
    fonts.font_data.insert(SEMIBOLD.into(), Arc::new(FontData::from_static(include_bytes!("../assets/Inter-SemiBold.ttf"))));
    // egui's own fonts stay as fallbacks, for symbols.
    let proportional = fonts.families.entry(FontFamily::Proportional).or_default();
    let mut bold = proportional.clone();
    proportional.insert(0, "inter".into());
    bold.insert(0, SEMIBOLD.into());
    fonts.families.insert(semibold(), bold);
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        s.text_styles = [
            (TextStyle::Heading, semibold_font(15.0)),
            (TextStyle::Body, FontId::proportional(13.0)),
            (TextStyle::Button, FontId::proportional(13.0)),
            (TextStyle::Small, FontId::proportional(11.0)),
            (TextStyle::Monospace, FontId::monospace(12.0)),
        ]
        .into();

        let sp = &mut s.spacing;
        sp.item_spacing = egui::vec2(8.0, 7.0);
        sp.button_padding = egui::vec2(9.0, 4.0);
        sp.interact_size.y = 25.0;
        sp.menu_margin = Margin::same(6);
        sp.window_margin = Margin::same(12);
        sp.tooltip_width = 260.0;
        sp.combo_height = 320.0;

        s.interaction.tooltip_delay = 0.4;
        s.interaction.selectable_labels = false;

        let v = &mut s.visuals;
        v.panel_fill = PANEL;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.window_corner_radius = CornerRadius::same(10);
        v.menu_corner_radius = CornerRadius::same(8);
        v.extreme_bg_color = WORKSPACE;
        v.faint_bg_color = RAISED.gamma_multiply(0.5);
        v.weak_text_color = Some(WEAK);
        v.warn_fg_color = WARN;
        v.error_fg_color = ERROR;
        v.hyperlink_color = ACCENT;
        v.selection.bg_fill = ACCENT_BG;
        v.selection.stroke = Stroke::new(1.0, Color32::from_rgb(0xe4, 0xec, 0xff));
        v.slider_trailing_fill = true;

        let w = &mut v.widgets;
        for (state, fill, stroke, text) in [
            (&mut w.noninteractive, PANEL, BORDER, TEXT),
            (&mut w.inactive, RAISED, RAISED, TEXT),
            (&mut w.hovered, RAISED_HOVER, BORDER, Color32::WHITE),
            (&mut w.active, ACCENT_BG, ACCENT, Color32::WHITE),
            (&mut w.open, RAISED_HOVER, ACCENT, Color32::WHITE),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = Stroke::new(1.0, stroke);
            state.fg_stroke = Stroke::new(1.0, text);
            state.corner_radius = CornerRadius::same(6);
            state.expansion = 0.0;
        }
        // The slider rail sits on the panel, so it needs to stand out from it.
        w.inactive.bg_fill = Color32::from_rgb(0x44, 0x48, 0x52);
    });
}
