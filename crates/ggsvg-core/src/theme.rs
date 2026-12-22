#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub name: &'static str,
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
        }
    }
}
