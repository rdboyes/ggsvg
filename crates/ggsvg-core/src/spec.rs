use crate::Theme;

/// Which column feeds each aesthetic. `None` means not mapped (constants apply).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aes {
    pub x: Option<String>,
    pub y: Option<String>,
    /// Numeric → continuous gradient; text → categorical palette.
    pub color: Option<String>,
    /// Numeric only.
    pub alpha: Option<String>,
    /// Numeric only.
    pub size: Option<String>,
}

/// Values used for aesthetics that are not mapped to a column.
#[derive(Debug, Clone, PartialEq)]
pub struct Constants {
    /// Hex color; `None` uses the theme's mark color.
    pub color: Option<String>,
    pub alpha: f64,
    /// Point radius in px.
    pub size: f64,
    /// Stroke width for lines, in px.
    pub line_width: f64,
    /// Number of histogram bins.
    pub bins: usize,
}

impl Default for Constants {
    fn default() -> Self {
        Self { color: None, alpha: 0.85, size: 3.5, line_width: 2.0, bins: 20 }
    }
}

/// A visual channel that a column can be mapped to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    X,
    Y,
    Color,
    Alpha,
    Size,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Geom {
    #[default]
    Point,
    /// One line per color group (text color column), sorted by x.
    Line,
    /// Counts of x in equal-width bins; a text color column stacks the bars.
    Histogram,
}

impl Geom {
    pub const ALL: [Geom; 3] = [Geom::Point, Geom::Line, Geom::Histogram];

    pub fn name(self) -> &'static str {
        match self {
            Geom::Point => "Scatter",
            Geom::Line => "Line",
            Geom::Histogram => "Histogram",
        }
    }

    /// Whether this geom reads a column mapped to `channel`. Unused mappings are ignored.
    pub fn uses(self, channel: Channel) -> bool {
        use Channel::*;
        match self {
            Geom::Point => true,
            Geom::Line => matches!(channel, X | Y | Color),
            Geom::Histogram => matches!(channel, X | Color),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlotSpec {
    pub geom: Geom,
    pub aes: Aes,
    pub constants: Constants,
    pub theme: Theme,
    pub width: f64,
    pub height: f64,
    pub title: String,
    /// Axis label overrides; `None` uses the column name.
    pub x_label: Option<String>,
    pub y_label: Option<String>,
}

impl Default for PlotSpec {
    fn default() -> Self {
        Self {
            geom: Geom::default(),
            aes: Aes::default(),
            constants: Constants::default(),
            theme: Theme::default(),
            width: 640.0,
            height: 440.0,
            title: String::new(),
            x_label: None,
            y_label: None,
        }
    }
}
