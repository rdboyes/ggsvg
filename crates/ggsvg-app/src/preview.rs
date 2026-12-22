use eframe::egui;
use resvg::{tiny_skia, usvg};

/// Rasterizes SVG for on-screen preview. The exported file is the SVG string itself.
pub struct Rasterizer {
    fonts: usvg::FontdbResolver,
}

impl Rasterizer {
    pub fn new() -> Self {
        Self { fonts: usvg::FontdbResolver::system() }
    }

    /// Renders `svg` at `scale`× its natural size.
    pub fn rasterize(&self, svg: &str, scale: f32) -> Result<egui::ColorImage, String> {
        let resolvers = usvg::Resolvers { font: &self.fonts, ..usvg::Resolvers::default() };
        let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers).map_err(|e| e.to_string())?;
        let size = tree.size();
        let (w, h) = ((size.width() * scale).ceil() as u32, (size.height() * scale).ceil() as u32);
        let mut pixmap = tiny_skia::Pixmap::new(w.max(1), h.max(1)).ok_or("preview too large")?;
        resvg::render(&tree, tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
        Ok(egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], pixmap.data()))
    }
}
