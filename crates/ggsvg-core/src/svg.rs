use std::fmt::Write;

/// Minimal SVG text builder. Numbers are rounded to 2 decimals to keep files small.
pub struct Svg {
    buf: String,
}

pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// Rounds to 2 decimals and drops trailing zeros.
pub fn n(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

impl Svg {
    pub fn new(width: f64, height: f64, font_family: &str) -> Self {
        let mut buf = String::new();
        let _ = write!(
            buf,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{f}">"#,
            w = n(width),
            h = n(height),
            f = esc(font_family)
        );
        buf.push('\n');
        Self { buf }
    }

    pub fn raw(&mut self, s: &str) {
        self.buf.push_str(s);
        self.buf.push('\n');
    }

    pub fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, attrs: &str) {
        self.raw(&format!(
            r#"<rect x="{}" y="{}" width="{}" height="{}" {attrs}/>"#,
            n(x),
            n(y),
            n(w.max(0.0)),
            n(h.max(0.0))
        ));
    }

    pub fn line(&mut self, x1: f64, y1: f64, x2: f64, y2: f64, attrs: &str) {
        self.raw(&format!(
            r#"<line x1="{}" y1="{}" x2="{}" y2="{}" {attrs}/>"#,
            n(x1),
            n(y1),
            n(x2),
            n(y2)
        ));
    }

    pub fn circle(&mut self, cx: f64, cy: f64, r: f64, attrs: &str) {
        self.raw(&format!(r#"<circle cx="{}" cy="{}" r="{}" {attrs}/>"#, n(cx), n(cy), n(r)));
    }

    pub fn polyline(&mut self, pts: &[(f64, f64)], attrs: &str) {
        let points: Vec<String> = pts.iter().map(|(x, y)| format!("{},{}", n(*x), n(*y))).collect();
        self.raw(&format!(r#"<polyline points="{}" fill="none" {attrs}/>"#, points.join(" ")));
    }

    pub fn polygon(&mut self, pts: &[(f64, f64)], attrs: &str) {
        let points: Vec<String> = pts.iter().map(|(x, y)| format!("{},{}", n(*x), n(*y))).collect();
        self.raw(&format!(r#"<polygon points="{}" {attrs}/>"#, points.join(" ")));
    }

    pub fn path(&mut self, d: &str, attrs: &str) {
        self.raw(&format!(r#"<path d="{d}" {attrs}/>"#));
    }

    pub fn text(&mut self, x: f64, y: f64, s: &str, attrs: &str) {
        self.raw(&format!(r#"<text x="{}" y="{}" {attrs}>{}</text>"#, n(x), n(y), esc(s)));
    }

    pub fn open(&mut self, tag: &str) {
        self.raw(&format!("<{tag}>"));
    }

    pub fn close(&mut self, name: &str) {
        self.raw(&format!("</{name}>"));
    }

    pub fn finish(mut self) -> String {
        self.buf.push_str("</svg>\n");
        self.buf
    }
}
