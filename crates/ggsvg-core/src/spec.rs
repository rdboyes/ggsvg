use crate::Theme;

/// Which column feeds each aesthetic.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aes {
    pub x: Option<String>,
    pub y: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Geom {
    #[default]
    Point,
}

impl Geom {
    pub fn name(self) -> &'static str {
        match self {
            Geom::Point => "Scatter",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlotSpec {
    pub geom: Geom,
    pub aes: Aes,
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
            theme: Theme::default(),
            width: 640.0,
            height: 440.0,
            title: String::new(),
            x_label: None,
            y_label: None,
        }
    }
}
