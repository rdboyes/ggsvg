#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    /// Whether the background is dark (the GUI matches its own look to this).
    pub dark: bool,
    pub background: String,
    pub panel_background: String,
    pub panel_border: Option<String>,
    /// Gridline color; `None` for no grid.
    pub grid: Option<String>,
    /// Draw vertical gridlines (at x ticks).
    pub grid_x: bool,
    /// Draw horizontal gridlines (at y ticks).
    pub grid_y: bool,
    /// Axis line color; `None` for no axis lines or tick marks.
    pub axis_line: Option<String>,
    pub axis_line_width: f64,
    /// Draw the y axis line (the x axis line is always drawn when `axis_line` is set).
    pub y_axis_line: bool,
    /// Draw short tick marks on the axes.
    pub ticks: bool,
    /// Put y tick labels on the right of the panel.
    pub y_axis_right: bool,
    pub text: String,
    pub subtle_text: String,
    pub font_family: String,
    pub font_size: f64,
    /// Title size relative to `font_size`.
    pub title_scale: f64,
    pub title_bold: bool,
    pub legend: LegendPosition,
    /// Default mark color when nothing is mapped to color.
    pub mark: String,
    /// Categorical palette for text columns mapped to color; cycles when exhausted.
    pub palette: Vec<String>,
    /// Gradient stops (low → high) for numeric columns mapped to color.
    pub gradient: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegendPosition {
    Right,
    Left,
    Top,
    Bottom,
    None,
}

impl LegendPosition {
    pub const ALL: [LegendPosition; 5] =
        [LegendPosition::Right, LegendPosition::Left, LegendPosition::Top, LegendPosition::Bottom, LegendPosition::None];

    pub fn name(self) -> &'static str {
        match self {
            LegendPosition::Right => "right",
            LegendPosition::Left => "left",
            LegendPosition::Top => "top",
            LegendPosition::Bottom => "bottom",
            LegendPosition::None => "none",
        }
    }

    pub fn is_vertical(self) -> bool {
        matches!(self, LegendPosition::Right | LegendPosition::Left)
    }
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

impl Default for Theme {
    fn default() -> Self {
        Self::light()
    }
}

impl Theme {
    pub fn light() -> Self {
        Self {
            name: "Light",
            dark: false,
            background: "#ffffff".into(),
            panel_background: "#ffffff".into(),
            panel_border: None,
            grid: Some("#e6e6e3".into()),
            grid_x: true,
            grid_y: true,
            axis_line: Some("#8a8a85".into()),
            axis_line_width: 1.0,
            y_axis_line: true,
            ticks: true,
            y_axis_right: false,
            text: "#1f1f1c".into(),
            subtle_text: "#5f5f5a".into(),
            font_family: "Liberation Sans, Helvetica, Arial, sans-serif".into(),
            font_size: 12.0,
            title_scale: 1.35,
            title_bold: true,
            legend: LegendPosition::Right,
            mark: "#2f6fb0".into(),
            palette: strings(&["#2f6fb0", "#e0703a", "#3a9a5b", "#c94a63", "#7d5bb5", "#b38a1c", "#2a9ab0", "#8a6248"]),
            gradient: strings(&["#e8f0d4", "#7cc49a", "#2e8fa3", "#2f4f9a", "#2b1e5e"]),
        }
    }

    pub fn dark() -> Self {
        Self {
            name: "Dark",
            dark: true,
            background: "#18191c".into(),
            panel_background: "#18191c".into(),
            panel_border: None,
            grid: Some("#2c2e33".into()),
            axis_line: Some("#5c5f66".into()),
            text: "#ececea".into(),
            subtle_text: "#a5a6a2".into(),
            mark: "#6ea8e0".into(),
            palette: strings(&["#6ea8e0", "#f08a50", "#5cc27e", "#e66a85", "#a385dd", "#d9ad3c", "#4cc3d6", "#c09173"]),
            gradient: strings(&["#25205a", "#2f5aa8", "#2e9aa8", "#7fd09a", "#f0f5c8"]),
            ..Self::light()
        }
    }

    /// No axis lines or ticks; faint grid.
    pub fn minimal() -> Self {
        Self { name: "Minimal", axis_line: None, grid: Some("#efefec".into()), ..Self::light() }
    }

    /// Black axes, full panel border, no grid.
    pub fn classic() -> Self {
        Self {
            name: "Classic",
            panel_border: Some("#1f1f1c".into()),
            grid: None,
            axis_line: Some("#1f1f1c".into()),
            text: "#000000".into(),
            subtle_text: "#333333".into(),
            mark: "#1f1f1c".into(),
            ..Self::light()
        }
    }

    /// Grey panel with white gridlines.
    pub fn gray() -> Self {
        Self {
            name: "Gray",
            panel_background: "#ebebe8".into(),
            grid: Some("#ffffff".into()),
            axis_line: None,
            ..Self::light()
        }
    }

    /// Broadcast-news style: big bold title, horizontal gridlines only,
    /// a heavy baseline, no ticks, legend on top.
    pub fn news() -> Self {
        Self {
            name: "News",
            grid: Some("#cbcbcb".into()),
            grid_x: false,
            axis_line: Some("#333333".into()),
            axis_line_width: 1.8,
            y_axis_line: false,
            ticks: false,
            text: "#222222".into(),
            subtle_text: "#222222".into(),
            font_family: "Helvetica, Arial, Liberation Sans, sans-serif".into(),
            font_size: 13.0,
            title_scale: 1.9,
            legend: LegendPosition::Top,
            mark: "#1380a1".into(),
            palette: strings(&["#1380a1", "#faab18", "#990000", "#588300", "#6e3c8f", "#e2622b", "#5d6d75", "#c2387c"]),
            gradient: strings(&["#e5f1f5", "#8fc3d3", "#1380a1", "#0b4f66", "#06293a"]),
            ..Self::light()
        }
    }

    /// Financial-paper style: salmon paper background, horizontal gridlines,
    /// y labels on the right, regular-weight title, legend on top.
    pub fn finance() -> Self {
        Self {
            name: "Finance",
            background: "#fff1e5".into(),
            panel_background: "#fff1e5".into(),
            grid: Some("#e3d3c4".into()),
            grid_x: false,
            axis_line: Some("#66605c".into()),
            y_axis_line: false,
            y_axis_right: true,
            text: "#33302e".into(),
            subtle_text: "#66605c".into(),
            font_family: "Helvetica, Arial, Liberation Sans, sans-serif".into(),
            title_scale: 1.6,
            title_bold: false,
            legend: LegendPosition::Top,
            mark: "#0f5499".into(),
            palette: strings(&["#0f5499", "#990f3d", "#0d7680", "#ff7faa", "#96cc28", "#593380", "#ff8833", "#262a33"]),
            gradient: strings(&["#f2dfce", "#c2b5b9", "#7d8fb0", "#0f5499", "#0a2f5c"]),
            ..Self::light()
        }
    }

    pub fn presets() -> Vec<Theme> {
        vec![
            Self::light(),
            Self::dark(),
            Self::minimal(),
            Self::classic(),
            Self::gray(),
            Self::news(),
            Self::finance(),
        ]
    }
}
