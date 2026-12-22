//! Coordinate systems: map data positions (in transformed scale units) onto a panel on the page.

use std::f64::consts::TAU;

use crate::Rect;
use crate::scale::PosScale;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Cartesian { flip: bool },
    /// `theta_x`: x is the angle (y the radius); otherwise y is the angle.
    Polar { theta_x: bool },
}

/// One panel's coordinate system.
pub struct PanelCoord<'a> {
    pub rect: Rect,
    pub x: &'a PosScale,
    pub y: &'a PosScale,
    pub kind: Kind,
}

/// Fraction of the half-panel used for the polar radius (ggplot uses 0.4 of 0.5).
const POLAR_R: f64 = 0.8;
const MUNCH_STEPS: usize = 60;

impl PanelCoord<'_> {
    pub fn is_polar(&self) -> bool {
        matches!(self.kind, Kind::Polar { .. })
    }

    pub fn center(&self) -> (f64, f64) {
        ((self.rect.x0 + self.rect.x1) / 2.0, (self.rect.y0 + self.rect.y1) / 2.0)
    }

    /// Outer radius of a polar panel, in pixels.
    pub fn radius(&self) -> f64 {
        (self.rect.x1 - self.rect.x0).min(self.rect.y1 - self.rect.y0) / 2.0 * POLAR_R
    }

    /// (theta, r) scales of a polar coord.
    pub fn polar_scales(&self) -> (&PosScale, &PosScale) {
        match self.kind {
            Kind::Polar { theta_x: false } => (self.y, self.x),
            _ => (self.x, self.y),
        }
    }

    /// Page position of an angle fraction (0..1, clockwise from 12 o'clock) and radius fraction.
    pub fn polar_point(&self, t: f64, r: f64) -> (f64, f64) {
        let (cx, cy) = self.center();
        let a = t * TAU;
        let rr = r * self.radius();
        (cx + rr * a.sin(), cy - rr * a.cos())
    }

    pub fn to_page(&self, x: f64, y: f64) -> (f64, f64) {
        let r = &self.rect;
        match self.kind {
            Kind::Cartesian { flip: false } => (r.x0 + self.x.norm(x) * (r.x1 - r.x0), r.y1 - self.y.norm(y) * (r.y1 - r.y0)),
            Kind::Cartesian { flip: true } => (r.x0 + self.y.norm(y) * (r.x1 - r.x0), r.y1 - self.x.norm(x) * (r.y1 - r.y0)),
            Kind::Polar { theta_x } => {
                let (t, rad) = if theta_x { (self.x.norm(x), self.y.norm(y)) } else { (self.y.norm(y), self.x.norm(x)) };
                self.polar_point(t, rad.max(0.0))
            }
        }
    }

    /// A data-space path on the page; straight lines become arcs in polar coordinates.
    pub fn path(&self, pts: &[(f64, f64)]) -> Vec<(f64, f64)> {
        if !self.is_polar() || pts.len() < 2 {
            return pts.iter().map(|&(x, y)| self.to_page(x, y)).collect();
        }
        let mut out = Vec::with_capacity(pts.len() * 4);
        for w in pts.windows(2) {
            let ((x0, y0), (x1, y1)) = (w[0], w[1]);
            // Segments that sweep more of the circle get more steps.
            let (tx0, tx1) = self.theta_norm(x0, y0, x1, y1);
            let steps = (((tx1 - tx0).abs() * MUNCH_STEPS as f64).ceil() as usize).max(1);
            for k in 0..steps {
                let f = k as f64 / steps as f64;
                out.push(self.to_page(x0 + (x1 - x0) * f, y0 + (y1 - y0) * f));
            }
        }
        let &(x, y) = pts.last().unwrap();
        out.push(self.to_page(x, y));
        out
    }

    fn theta_norm(&self, x0: f64, y0: f64, x1: f64, y1: f64) -> (f64, f64) {
        match self.kind {
            Kind::Polar { theta_x: true } => (self.x.norm(x0), self.x.norm(x1)),
            _ => (self.y.norm(y0), self.y.norm(y1)),
        }
    }

    /// A closed polygon (data space) on the page.
    pub fn polygon(&self, pts: &[(f64, f64)]) -> Vec<(f64, f64)> {
        if !self.is_polar() {
            return self.path(pts);
        }
        let mut closed = pts.to_vec();
        if let Some(&first) = pts.first() {
            closed.push(first);
        }
        let mut out = self.path(&closed);
        out.pop();
        out
    }

    /// A data-space rectangle; a wedge or annulus sector in polar coordinates.
    pub fn rect(&self, xmin: f64, xmax: f64, ymin: f64, ymax: f64) -> Vec<(f64, f64)> {
        self.polygon(&[(xmin, ymin), (xmin, ymax), (xmax, ymax), (xmax, ymin)])
    }

    /// Page-space distance for a data-space width along x (for bar/box widths on flipped axes).
    pub fn x_span_px(&self) -> f64 {
        match self.kind {
            Kind::Cartesian { flip: true } => self.rect.y1 - self.rect.y0,
            _ => self.rect.x1 - self.rect.x0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::spec::Transform;

    fn s(lo: f64, hi: f64) -> PosScale {
        PosScale { levels: None, transform: Transform::Identity, range: (lo, hi), breaks: vec![], labels: vec![] }
    }

    #[test]
    fn maps_and_flips() {
        let (x, y) = (s(0.0, 10.0), s(0.0, 100.0));
        let rect = Rect::new(0.0, 0.0, 200.0, 100.0);
        let c = PanelCoord { rect, x: &x, y: &y, kind: Kind::Cartesian { flip: false } };
        assert_eq!(c.to_page(5.0, 25.0), (100.0, 75.0));
        let f = PanelCoord { rect, x: &x, y: &y, kind: Kind::Cartesian { flip: true } };
        assert_eq!(f.to_page(5.0, 25.0), (50.0, 50.0));
        let p = PanelCoord { rect, x: &x, y: &y, kind: Kind::Polar { theta_x: true } };
        let (px, py) = p.to_page(2.5, 100.0); // quarter turn, full radius: 3 o'clock
        assert!((px - (100.0 + 40.0)).abs() < 1e-9 && (py - 50.0).abs() < 1e-9, "{px} {py}");
    }
}
