//! Resolves aesthetic mappings into per-row visual values plus the scales that legends describe.

use crate::color;
use crate::scale;
use crate::{Channel, ColumnData, DataFrame, Error, Geom, PlotSpec, Result};

/// Radius range (px) for a numeric column mapped to size.
pub const SIZE_RANGE: (f64, f64) = (1.5, 9.0);
/// Opacity range for a numeric column mapped to alpha.
pub const ALPHA_RANGE: (f64, f64) = (0.15, 1.0);

#[derive(Debug, Clone)]
pub enum ColorScale {
    Constant(String),
    Categorical { title: String, levels: Vec<String>, colors: Vec<String> },
    Continuous { title: String, domain: (f64, f64), stops: Vec<String> },
}

impl ColorScale {
    pub fn continuous_color(stops: &[String], domain: (f64, f64), v: f64) -> String {
        color::sample(stops, (v - domain.0) / (domain.1 - domain.0))
    }
}

/// A numeric column mapped onto a numeric visual range.
#[derive(Debug, Clone)]
pub struct NumScale {
    pub title: String,
    pub domain: (f64, f64),
    pub range: (f64, f64),
    /// Interpolate in squared space (so circle *area* is proportional to the value).
    pub area: bool,
}

impl NumScale {
    pub fn map(&self, v: f64) -> f64 {
        let t = ((v - self.domain.0) / (self.domain.1 - self.domain.0)).clamp(0.0, 1.0);
        let (a, b) = self.range;
        if self.area { (a * a + (b * b - a * a) * t).sqrt() } else { a + (b - a) * t }
    }
}

/// Visual values for each plotted row, after dropping rows with missing values.
#[derive(Debug, Clone, Default)]
pub struct Rows {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    pub color: Vec<String>,
    pub alpha: Vec<f64>,
    pub size: Vec<f64>,
    /// Index into the categorical color levels (0 when color is not categorical).
    pub group: Vec<usize>,
}

#[derive(Debug, Clone)]
pub struct Resolved {
    pub rows: Rows,
    pub color: ColorScale,
    pub alpha: Option<NumScale>,
    pub size: Option<NumScale>,
}

fn numeric_opt<'a>(df: &'a DataFrame, name: &Option<String>) -> Result<Option<&'a [f64]>> {
    name.as_deref().map(|n| df.numeric(n)).transpose()
}

pub fn resolve(spec: &PlotSpec, df: &DataFrame) -> Result<Resolved> {
    let uses = |c: Channel| spec.geom.uses(c);
    let used = |c: Channel, v: &Option<String>| if uses(c) { v.clone() } else { None };
    let aes = crate::Aes {
        x: spec.aes.x.clone(),
        y: used(Channel::Y, &spec.aes.y),
        color: used(Channel::Color, &spec.aes.color),
        alpha: used(Channel::Alpha, &spec.aes.alpha),
        size: used(Channel::Size, &spec.aes.size),
    };
    let x_name = aes.x.as_deref().ok_or(Error::MissingAes("x"))?;
    let xs = df.numeric(x_name)?;
    let ys = match &aes.y {
        Some(name) => Some(df.numeric(name)?),
        None if uses(Channel::Y) => return Err(Error::MissingAes("y")),
        None => None,
    };
    let alpha_col = numeric_opt(df, &aes.alpha)?;
    let size_col = numeric_opt(df, &aes.size)?;
    let color_col = aes.color.as_deref().map(|n| df.column(n)).transpose()?;
    if spec.geom == Geom::Histogram && color_col.is_some_and(|c| c.is_numeric()) {
        return Err(Error::Unsupported("histograms can only be colored by a text column"));
    }

    let finite = |c: Option<&[f64]>, i: usize| c.is_none_or(|c| c[i].is_finite());
    let keep: Vec<usize> = (0..df.nrows())
        .filter(|&i| {
            xs[i].is_finite()
                && ys.is_none_or(|y| y[i].is_finite())
                && finite(alpha_col, i)
                && finite(size_col, i)
                && color_col.is_none_or(|c| match &c.data {
                    ColumnData::Numeric(v) => v[i].is_finite(),
                    ColumnData::Text(_) => true,
                })
        })
        .collect();
    if keep.is_empty() {
        return Err(Error::NoValidRows);
    }

    let num_scale = |col: Option<&[f64]>, name: &Option<String>, range, area| {
        col.map(|c| NumScale {
            title: name.clone().unwrap_or_default(),
            domain: scale::extent(keep.iter().map(|&i| c[i])).unwrap(),
            range,
            area,
        })
    };
    let alpha = num_scale(alpha_col, &aes.alpha, ALPHA_RANGE, false);
    let size = num_scale(size_col, &aes.size, SIZE_RANGE, true);

    let theme = &spec.theme;
    let color = match color_col {
        None => ColorScale::Constant(spec.constants.color.clone().unwrap_or_else(|| theme.mark.clone())),
        Some(c) => match &c.data {
            ColumnData::Numeric(v) => ColorScale::Continuous {
                title: c.name.clone(),
                domain: scale::extent(keep.iter().map(|&i| v[i])).unwrap(),
                stops: theme.gradient.clone(),
            },
            ColumnData::Text(v) => {
                let mut levels: Vec<String> = Vec::new();
                for &i in &keep {
                    let l = label(&v[i]);
                    if !levels.contains(&l) {
                        levels.push(l);
                    }
                }
                let colors = (0..levels.len()).map(|k| theme.palette[k % theme.palette.len().max(1)].clone()).collect();
                ColorScale::Categorical { title: c.name.clone(), levels, colors }
            }
        },
    };

    let mut rows = Rows::default();
    for &i in &keep {
        rows.x.push(xs[i]);
        if let Some(ys) = ys {
            rows.y.push(ys[i]);
        }
        rows.alpha.push(alpha.as_ref().map_or(spec.constants.alpha, |s| s.map(alpha_col.unwrap()[i])));
        rows.size.push(size.as_ref().map_or(spec.constants.size, |s| s.map(size_col.unwrap()[i])));
        let mut group = 0;
        rows.color.push(match (&color, color_col.map(|c| &c.data)) {
            (ColorScale::Continuous { domain, stops, .. }, Some(ColumnData::Numeric(v))) => {
                ColorScale::continuous_color(stops, *domain, v[i])
            }
            (ColorScale::Categorical { levels, colors, .. }, Some(ColumnData::Text(v))) => {
                let l = label(&v[i]);
                let k = levels.iter().position(|x| *x == l).unwrap();
                group = k;
                colors[k].clone()
            }
            (ColorScale::Constant(c), _) => c.clone(),
            _ => unreachable!("color scale matches column type"),
        });
        rows.group.push(group);
    }
    Ok(Resolved { rows, color, alpha, size })
}

/// Empty text cells form their own "NA" category.
fn label(s: &str) -> String {
    if s.is_empty() { "NA".into() } else { s.to_owned() }
}
