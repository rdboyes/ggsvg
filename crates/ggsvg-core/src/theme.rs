#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: &'static str,
    /// Whether the background is dark (the GUI matches its own look to this).
    pub dark: bool,
    pub background: String,
    pub panel_background: String,
    pub panel_border: Option<String>,
    pub grid: Option<String>,
    pub axis_line: Option<String>,
    pub text: String,
    pub subtle_text: String,
    pub font_family: String,
    pub font_size: f64,
    /// Default mark color when nothing is mapped to color.
    pub mark: String,
    /// Categorical palette for text columns mapped to color; cycles when exhausted.
    pub palette: Vec<String>,
    /// Gradient stops (low → high) for numeric columns mapped to color.
    pub gradient: Vec<String>,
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
            axis_line: Some("#8a8a85".into()),
            text: "#1f1f1c".into(),
            subtle_text: "#5f5f5a".into(),
            font_family: "Liberation Sans, Helvetica, Arial, sans-serif".into(),
            font_size: 12.0,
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

    pub fn presets() -> Vec<Theme> {
        vec![Self::light(), Self::dark(), Self::minimal(), Self::classic(), Self::gray()]
    }
}
