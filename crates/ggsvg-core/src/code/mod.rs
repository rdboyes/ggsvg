//! Writes a chart as a script for another plotting library: ggplot2 (R), plotnine (Python) or
//! TidierPlots (Julia).
//!
//! The scripts reproduce the look of the chart. One pixel becomes one point (1/72 inch) in R and
//! Python, so font and point sizes keep their numbers.

mod ggplot;
mod tidier;

use crate::build::{self, AesScale, Built};
use crate::data::{Column, ColumnData};
use crate::spec::*;
use crate::stat::math;
use crate::{DataFrame, Result};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    R,
    Python,
    Julia,
}

impl Language {
    pub const ALL: [Language; 3] = [Language::R, Language::Python, Language::Julia];

    pub fn name(self) -> &'static str {
        match self {
            Language::R => "R",
            Language::Python => "Python",
            Language::Julia => "Julia",
        }
    }

    /// The plotting library that the code uses.
    pub fn library(self) -> &'static str {
        match self {
            Language::R => "ggplot2",
            Language::Python => "plotnine",
            Language::Julia => "TidierPlots",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Language::R => "R",
            Language::Python => "py",
            Language::Julia => "jl",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Code {
    pub text: String,
    /// What the library can't do, or does differently. Also written at the top of `text`.
    pub notes: Vec<String>,
}

/// The chart as a script. `csv` is the path the script reads the data from.
pub fn generate(spec: &PlotSpec, df: &DataFrame, csv: &str, language: Language) -> Result<Code> {
    let chart = Chart { spec, df, built: build::build(spec, df)?, csv };
    Ok(match language {
        Language::R | Language::Python => ggplot::write(&chart, language == Language::Python),
        Language::Julia => tidier::write(&chart),
    })
}

/// Channels that get a legend.
const LEGENDS: [Channel; 6] = [Channel::Color, Channel::Fill, Channel::Size, Channel::Alpha, Channel::Shape, Channel::Linetype];

struct Chart<'a> {
    spec: &'a PlotSpec,
    df: &'a DataFrame,
    built: Built,
    csv: &'a str,
}

fn is_reference(g: Geom) -> bool {
    matches!(g, Geom::HLine | Geom::VLine | Geom::ABLine)
}

impl<'a> Chart<'a> {
    /// The column that a layer draws with on `ch`.
    fn column(&self, l: &'a Layer, ch: Channel) -> Option<&'a str> {
        if is_reference(l.geom) { None } else { l.column(&self.spec.aes, ch) }
    }

    fn data(&self, name: &str) -> &'a Column {
        self.df.column(name).expect("the chart was built, so its columns exist")
    }

    fn is_text(&self, name: &str) -> bool {
        !self.data(name).is_numeric()
    }

    /// Columns the chart reads, in file order, with their index.
    fn used(&self) -> Vec<(usize, &'a Column)> {
        let mut names: Vec<&str> = self.spec.facet.columns();
        for l in &self.spec.layers {
            names.extend(Channel::ALL.into_iter().filter_map(|ch| self.column(l, ch)));
        }
        let first = |name: &str| self.df.columns.iter().position(|c| c.name == name);
        self.df.columns.iter().enumerate().filter(|(i, c)| names.contains(&c.name.as_str()) && first(&c.name) == Some(*i)).collect()
    }

    /// The distance between neighbouring positions of a layer (1 for text), as the layer's
    /// widths are relative to it.
    fn resolution(&self, l: &'a Layer, ch: Channel) -> f64 {
        let Some(name) = self.column(l, ch) else { return 1.0 };
        let scale = if ch == Channel::X { &self.spec.scales.x } else { &self.spec.scales.y };
        match &self.data(name).data {
            ColumnData::Text(_) => 1.0,
            ColumnData::Numeric(v) => {
                let v: Vec<f64> = v.iter().map(|x| scale.transform.apply(*x)).filter(|x| x.is_finite()).collect();
                math::resolution(&v, false)
            }
        }
    }

    /// Width of a bar, box, … in data units.
    fn width(&self, l: &'a Layer) -> f64 {
        let default = match l.geom {
            Geom::ErrorBar => 0.5,
            Geom::Tile => 1.0,
            _ => 0.9,
        };
        l.params.width.unwrap_or(default) * self.resolution(l, Channel::X)
    }

    /// Whether a numeric column is drawn with a color, shape, … per value, because another layer
    /// has text on the same scale.
    fn as_text(&self, ch: Channel, name: &str) -> bool {
        LEGENDS.contains(&ch) && !self.is_text(name) && matches!(self.built.aes.get(&ch), Some(AesScale::Discrete { .. }))
    }

    /// The method a smooth uses: loess for small groups, a line for large ones.
    fn method(&self, l: &Layer) -> SmoothMethod {
        l.params.method.unwrap_or_else(|| {
            let discrete: Vec<&Column> = Channel::ALL
                .into_iter()
                .filter_map(|ch| self.spec.layers.iter().find(|m| std::ptr::eq(*m, l)).and_then(|m| self.column(m, ch)))
                .chain(self.spec.facet.columns())
                .map(|c| self.data(c))
                .filter(|c| !c.is_numeric())
                .collect();
            let mut sizes = std::collections::HashMap::new();
            for i in 0..self.df.nrows() {
                let key: Vec<String> = discrete.iter().map(|c| c.cell(i)).collect();
                *sizes.entry(key).or_insert(0) += 1;
            }
            if sizes.values().all(|n| *n < 1000) { SmoothMethod::Loess } else { SmoothMethod::Lm }
        })
    }

    /// The title of a legend, if it is not the name of the column.
    fn legend_title(&self, ch: Channel) -> Option<&str> {
        let title = self.built.aes.get(&ch)?.title();
        let same = self.spec.layers.iter().filter_map(|l| self.column(l, ch)).next();
        (same != Some(title) || same.is_some_and(|c| self.as_text(ch, c))).then_some(title)
    }

    /// The range of the data on an axis, if it is the same in every panel.
    fn range(&self, ch: Channel) -> Option<(f64, f64)> {
        let (scale, all, free) = if ch == Channel::X {
            (&self.spec.scales.x, [Channel::X, Channel::Xmin, Channel::Xmax, Channel::Xend], "free x")
        } else {
            (&self.spec.scales.y, [Channel::Y, Channel::Ymin, Channel::Ymax, Channel::Yend], "free y")
        };
        let scales = match &self.spec.facet {
            Facet::None => FacetScales::Fixed,
            Facet::Wrap { scales, .. } | Facet::Grid { scales, .. } => *scales,
        };
        if scale.transform != Transform::Identity || scales == FacetScales::Free || scales.name() == free {
            return None;
        }
        let mut range = (f64::INFINITY, f64::NEG_INFINITY);
        for l in &self.spec.layers {
            for col in all.into_iter().filter_map(|c| self.column(l, c)) {
                if let ColumnData::Numeric(v) = &self.data(col).data {
                    // Values outside of the limits are not drawn.
                    let inside = |x: &&f64| x.is_finite() && scale.limits.0.is_none_or(|a| **x >= a) && scale.limits.1.is_none_or(|b| **x <= b);
                    range = v.iter().filter(inside).fold(range, |(a, b), x| (a.min(*x), b.max(*x)));
                }
            }
        }
        (range.0 < range.1).then_some(range)
    }

    /// Width of the bins of a histogram that has a number of bins, if it is the same in every panel.
    /// An edge of the bins is at half of it.
    fn bin_width(&self, l: &Layer) -> Option<f64> {
        let (lo, hi) = self.range(Channel::X)?;
        (l.params.bins > 1).then(|| (hi - lo) / (l.params.bins - 1) as f64)
    }

    /// Whether an axis has limits, which other libraries divide into bins instead of the data.
    fn limited(&self) -> bool {
        is_set(self.spec.scales.x.limits) || is_set(self.spec.scales.y.limits)
    }

    /// Whether layers use different text columns on one scale.
    fn mixed(&self, ch: Channel) -> bool {
        let mut cols: Vec<&str> = self.spec.layers.iter().filter_map(|l| self.column(l, ch)).collect();
        cols.sort();
        cols.dedup();
        cols.len() > 1 && matches!(self.built.aes.get(&ch), Some(AesScale::Discrete { .. }))
    }

    /// Limits of the x and y scales, and of the zoom.
    fn zoom(&self) -> (Limits, Limits) {
        match self.spec.coord {
            Coord::Cartesian { xlim, ylim, .. } => (xlim, ylim),
            Coord::Polar { .. } => ((None, None), (None, None)),
        }
    }
}

type Limits = (Option<f64>, Option<f64>);

/// Background of facet titles, which is not a part of the theme.
fn strip_color(t: &crate::Theme) -> &'static str {
    match t.name {
        _ if t.dark => "#2c2e33",
        "Gray" => "#d4d4d1",
        _ => "#d9d9d6",
    }
}

fn is_set(l: Limits) -> bool {
    l.0.is_some() || l.1.is_some()
}

/// A number as short as possible, with at most `digits` significant digits.
fn short(v: f64, digits: i32) -> String {
    if v == 0.0 || !v.is_finite() {
        return "0".into();
    }
    let scale = 10f64.powi(digits - 1 - v.abs().log10().floor() as i32);
    let r = if scale.is_finite() && scale > 0.0 { (v * scale).round() / scale } else { v };
    // `{}` never uses an exponent, so very large and very small numbers get one here.
    if r.abs() >= 1e15 || r.abs() < 1e-7 { format!("{r:e}") } else { format!("{r}") }
}

/// A size on the page.
fn size(v: f64) -> String {
    short((v * 100.0).round() / 100.0, 6)
}

/// A value from the data or the settings.
fn num(v: f64) -> String {
    short(v, 12)
}

/// A double-quoted string. Works in all three languages; Julia also needs `$` escaped.
fn quote(s: &str, language: Language) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '$' if language == Language::Julia => out.push_str("\\$"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

const WIDTH: usize = 88;

fn indent(s: &str, by: usize) -> String {
    let pad = " ".repeat(by);
    s.lines().map(|l| if l.is_empty() { String::new() } else { format!("{pad}{l}") }).collect::<Vec<_>>().join("\n")
}

/// `name(a, b)`, with one argument per line if it is long.
fn call(name: &str, args: &[String], step: usize) -> String {
    let one = format!("{name}({})", args.join(", "));
    if !one.contains('\n') && one.chars().count() <= WIDTH - 2 * step {
        return one;
    }
    format!("{name}(\n{}\n)", indent(&args.join(",\n"), step))
}

/// Notes as comments, wrapped to a readable width.
fn comments(notes: &[String]) -> String {
    let mut out = String::new();
    for note in notes {
        let mut line = String::from("# -");
        for word in note.split_whitespace() {
            if line.chars().count() + word.chars().count() + 1 > WIDTH {
                out.push_str(&line);
                out.push('\n');
                line = "#  ".into();
            }
            line.push(' ');
            line.push_str(word);
        }
        out.push_str(&line);
        out.push('\n');
    }
    out
}

fn add_note(notes: &mut Vec<String>, note: impl Into<String>) {
    let note = note.into();
    if !notes.contains(&note) {
        notes.push(note);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers() {
        assert_eq!(num(0.1 + 0.2), "0.3");
        assert_eq!(num(-1500.0), "-1500");
        assert_eq!(num(0.0), "0");
        assert_eq!(num(2.5e-9), "2.5e-9");
        assert_eq!(num(1e20), "1e20");
        assert_eq!(size(16.2000001), "16.2");
    }

    #[test]
    fn strings() {
        assert_eq!(quote("a \"b\" \\ $c\n", Language::R), r#""a \"b\" \\ $c\n""#);
        assert_eq!(quote("$c", Language::Julia), r#""\$c""#);
    }

    #[test]
    fn long_calls_are_split() {
        assert_eq!(call("f", &["a = 1".into(), "b".into()], 2), "f(a = 1, b)");
        let long = call("f", &["a".repeat(50), "b".repeat(50)], 2);
        assert_eq!(long, format!("f(\n  {},\n  {}\n)", "a".repeat(50), "b".repeat(50)));
    }
}
