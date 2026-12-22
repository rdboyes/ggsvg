//! Where each part of a rendered chart sits, in SVG pixel coordinates — for hit-testing in a GUI.

/// A part of the chart that can be selected or dropped onto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Element {
    Title,
    Subtitle,
    Caption,
    XAxis,
    YAxis,
    /// The plotting area: marks and their aesthetics.
    Panel,
    Legend,
    /// A facet strip label.
    Strip,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

impl Rect {
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self { x0, y0, x1, y1 }
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        (self.x0..=self.x1).contains(&x) && (self.y0..=self.y1).contains(&y)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Layout {
    /// Regions in hit-test priority order; an element may have several.
    pub regions: Vec<(Element, Rect)>,
}

impl Layout {
    /// The element under (`x`, `y`), if any.
    pub fn hit(&self, x: f64, y: f64) -> Option<Element> {
        self.regions.iter().find(|(_, r)| r.contains(x, y)).map(|(e, _)| *e)
    }

    /// The smallest rectangle covering every region of `element`.
    pub fn bounds(&self, element: Element) -> Option<Rect> {
        self.rects(element).reduce(|a, b| Rect::new(a.x0.min(b.x0), a.y0.min(b.y0), a.x1.max(b.x1), a.y1.max(b.y1)))
    }

    pub fn rects(&self, element: Element) -> impl Iterator<Item = Rect> + '_ {
        self.regions.iter().filter(move |(e, _)| *e == element).map(|(_, r)| *r)
    }
}
