//! The build pipeline (ggplot's `ggplot_build`): mappings → groups → facets → transforms →
//! stats → geom setup → positions → trained scales → mapped aesthetics.

use std::collections::BTreeMap;

use crate::data::{ColumnData, DataFrame};
use crate::frame::{Frame, Vals};
use crate::palette;
use crate::scale::{self, PosScale};
use crate::spec::{Channel, Coord, Facet, Geom, Layer, Linetype, Params, PlotSpec, Shape};
use crate::stat::{self, StatCtx, math};
use crate::{Error, Result};

/// One facet panel's place in the grid and its strip labels.
#[derive(Debug, Clone, PartialEq)]
pub struct PanelInfo {
    pub row: usize,
    pub col: usize,
    pub strip_top: Option<String>,
    pub strip_right: Option<String>,
    /// Indices into `Built::x_scales` / `y_scales`.
    pub x_scale: usize,
    pub y_scale: usize,
}

#[derive(Debug, Clone)]
pub struct BuiltLayer {
    pub geom: Geom,
    pub params: Params,
    pub data: Frame,
}

/// A trained non-position scale, for drawing a legend.
#[derive(Debug, Clone, PartialEq)]
pub enum AesScale {
    /// Levels and the visual value of each (hex color, shape or linetype name).
    Discrete { title: String, levels: Vec<String>, values: Vec<String> },
    Continuous { title: String, domain: (f64, f64) },
}

impl AesScale {
    pub fn title(&self) -> &str {
        match self {
            AesScale::Discrete { title, .. } | AesScale::Continuous { title, .. } => title,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Built {
    pub layers: Vec<BuiltLayer>,
    pub panels: Vec<PanelInfo>,
    pub nrow: usize,
    pub ncol: usize,
    pub x_scales: Vec<PosScale>,
    pub y_scales: Vec<PosScale>,
    pub aes: BTreeMap<Channel, AesScale>,
    pub x_title: String,
    pub y_title: String,
}

const X_VARS: [&str; 4] = ["x", "xmin", "xmax", "xend"];
const Y_VARS: [&str; 7] = ["y", "ymin", "ymax", "yend", "lower", "middle", "upper"];

fn var(channel: Channel) -> &'static str {
    channel.name()
}

/// Facet panel of every data row, and the panel layout.
fn facet_panels(spec: &PlotSpec, df: &DataFrame) -> Result<(Vec<usize>, Vec<PanelInfo>, usize, usize)> {
    let levels_of = |name: &str| -> Result<(Vec<String>, Vec<String>)> {
        let c = df.column(name)?;
        let cells: Vec<String> = (0..df.nrows()).map(|i| {
            let s = c.cell(i);
            if s.is_empty() { "NA".into() } else { s }
        }).collect();
        let mut lv = cells.clone();
        sort_levels(&mut lv, c.is_numeric());
        lv.dedup();
        Ok((cells, lv))
    };
    let free = spec.facet.scales();
    match &spec.facet {
        Facet::None => Ok((vec![0; df.nrows()], vec![PanelInfo { row: 0, col: 0, strip_top: None, strip_right: None, x_scale: 0, y_scale: 0 }], 1, 1)),
        Facet::Wrap { column, ncol, .. } => {
            let (cells, lv) = levels_of(column)?;
            let n = lv.len();
            let ncol = ncol.unwrap_or_else(|| (n as f64).sqrt().ceil() as usize).clamp(1, n.max(1));
            let nrow = n.div_ceil(ncol);
            let panels = lv
                .iter()
                .enumerate()
                .map(|(i, l)| PanelInfo {
                    row: i / ncol,
                    col: i % ncol,
                    strip_top: Some(l.clone()),
                    strip_right: None,
                    x_scale: if free.free_x() { i } else { 0 },
                    y_scale: if free.free_y() { i } else { 0 },
                })
                .collect();
            let idx = cells.iter().map(|c| lv.iter().position(|l| l == c).unwrap()).collect();
            Ok((idx, panels, nrow, ncol))
        }
        Facet::Grid { rows, cols, .. } => {
            let r = rows.as_deref().map(levels_of).transpose()?;
            let c = cols.as_deref().map(levels_of).transpose()?;
            let rl = r.as_ref().map_or(vec![String::new()], |r| r.1.clone());
            let cl = c.as_ref().map_or(vec![String::new()], |c| c.1.clone());
            let mut panels = Vec::new();
            for (i, rv) in rl.iter().enumerate() {
                for (j, cv) in cl.iter().enumerate() {
                    panels.push(PanelInfo {
                        row: i,
                        col: j,
                        strip_top: (c.is_some() && i == 0).then(|| cv.clone()),
                        strip_right: (r.is_some() && j == cl.len() - 1).then(|| rv.clone()),
                        x_scale: if free.free_x() { j } else { 0 },
                        y_scale: if free.free_y() { i } else { 0 },
                    });
                }
            }
            let idx = (0..df.nrows())
                .map(|k| {
                    let i = r.as_ref().map_or(0, |r| r.1.iter().position(|l| *l == r.0[k]).unwrap());
                    let j = c.as_ref().map_or(0, |c| c.1.iter().position(|l| *l == c.0[k]).unwrap());
                    i * cl.len() + j
                })
                .collect();
            Ok((idx, panels, rl.len(), cl.len()))
        }
    }
}

/// Sorts levels: numerically for numeric columns, alphabetically otherwise (as R sorts factors).
fn sort_levels(v: &mut [String], numeric: bool) {
    if numeric {
        v.sort_by(|a, b| a.parse::<f64>().unwrap_or(f64::NAN).total_cmp(&b.parse::<f64>().unwrap_or(f64::NAN)));
    } else {
        v.sort();
    }
}

/// Levels of text columns mapped to x (or y) across layers, if that axis is discrete.
fn discrete_levels(spec: &PlotSpec, df: &DataFrame, ch: Channel) -> Result<Option<Vec<String>>> {
    let mut any_text = false;
    let mut any_num = false;
    let mut levels: Vec<String> = Vec::new();
    for l in &spec.layers {
        let Some(name) = l.column(&spec.aes, ch) else { continue };
        let c = df.column(name)?;
        match &c.data {
            ColumnData::Numeric(_) => any_num = true,
            ColumnData::Text(v) => {
                any_text = true;
                levels.extend(v.iter().map(|s| if s.is_empty() { "NA".to_string() } else { s.clone() }));
            }
        }
    }
    if any_text && any_num {
        return Err(Error::Unsupported("an axis can't mix text and numeric columns across layers"));
    }
    if !any_text {
        return Ok(None);
    }
    sort_levels(&mut levels, false);
    levels.dedup();
    Ok(Some(levels))
}

/// Builds the layer's raw frame from the data: one row per data row, columns per mapped channel.
fn layer_frame(
    spec: &PlotSpec,
    layer: &Layer,
    df: &DataFrame,
    panel_of: &[usize],
    x_levels: &Option<Vec<String>>,
    y_levels: &Option<Vec<String>>,
) -> Result<Frame> {
    let n = df.nrows();
    let mut f = Frame::new(n);
    f.panel = panel_of.to_vec();
    let mut keep = vec![true; n];
    let mut group_keys: Vec<Vec<String>> = vec![Vec::new(); n];
    let mut explicit_group: Option<Vec<String>> = None;

    for ch in Channel::ALL {
        let Some(name) = layer.column(&spec.aes, ch) else { continue };
        let c = df.column(name)?;
        if !layer.geom.accepts(ch, c.is_numeric()) {
            return Err(Error::Mismatch { column: name.to_owned(), channel: ch.name(), geom: layer.geom.name() });
        }
        let levels = match ch {
            Channel::X => x_levels.as_ref(),
            Channel::Y => y_levels.as_ref(),
            _ => None,
        };
        let vals = match (&c.data, levels) {
            (ColumnData::Text(v), Some(lv)) => {
                for (i, s) in v.iter().enumerate() {
                    group_keys[i].push(s.clone());
                }
                Vals::Num(v.iter().map(|s| {
                    let s = if s.is_empty() { "NA" } else { s };
                    (lv.iter().position(|l| l == s).unwrap() + 1) as f64
                }).collect())
            }
            (ColumnData::Numeric(v), _) if ch == Channel::Label => Vals::Cat(v.iter().map(|x| scale::format_number(*x)).collect()),
            (ColumnData::Numeric(v), _) if ch == Channel::Group => Vals::Cat(v.iter().map(|x| scale::format_number(*x)).collect()),
            (ColumnData::Numeric(v), _) => {
                for (i, x) in v.iter().enumerate() {
                    if !x.is_finite() {
                        keep[i] = false;
                    }
                }
                Vals::Num(v.clone())
            }
            (ColumnData::Text(v), None) => {
                let v: Vec<String> = v.iter().map(|s| if s.is_empty() { "NA".into() } else { s.clone() }).collect();
                if ch != Channel::Label && ch != Channel::Group {
                    for (i, s) in v.iter().enumerate() {
                        group_keys[i].push(s.clone());
                    }
                }
                Vals::Cat(v)
            }
        };
        if ch == Channel::Group {
            if let Vals::Cat(v) = &vals {
                explicit_group = Some(v.clone());
            }
            continue;
        }
        f.set(var(ch), vals);
    }

    // Groups: an explicit group column, else the interaction of all discrete variables.
    let keys: Vec<String> = match &explicit_group {
        Some(g) => g.clone(),
        None => group_keys.iter().map(|k| k.join("\u{1f}")).collect(),
    };
    let mut uniq = keys.clone();
    uniq.sort();
    uniq.dedup();
    f.group = keys.iter().map(|k| uniq.binary_search(k).unwrap()).collect();

    // Continuous position transforms and scale limits (values outside are dropped).
    for (names, s, discrete) in [(&X_VARS[..], &spec.scales.x, x_levels.is_some()), (&Y_VARS[..], &spec.scales.y, y_levels.is_some())] {
        if discrete {
            continue;
        }
        for name in names {
            if let Some(v) = f.num_mut(name) {
                for (i, x) in v.iter_mut().enumerate() {
                    let outside = s.limits.0.is_some_and(|lo| *x < lo) || s.limits.1.is_some_and(|hi| *x > hi);
                    *x = if outside { f64::NAN } else { s.transform.apply(*x) };
                    if !x.is_finite() {
                        keep[i] = false;
                    }
                }
            }
        }
    }
    let rows: Vec<usize> = (0..n).filter(|&i| keep[i]).collect();
    Ok(f.take(&rows))
}

/// Range of the given columns in each panel (finite values only).
fn ranges(frames: &[&Frame], vars: &[&str], panel_scale: &[usize], n_scales: usize) -> Vec<Option<(f64, f64)>> {
    let mut out: Vec<Option<(f64, f64)>> = vec![None; n_scales];
    let mut add = |s: usize, v: f64| {
        if v.is_finite() {
            out[s] = Some(out[s].map_or((v, v), |(a, b)| (a.min(v), b.max(v))));
        }
    };
    for f in frames {
        for name in vars {
            if let Some(v) = f.num(name) {
                for (i, x) in v.iter().enumerate() {
                    add(panel_scale[f.panel[i]], *x);
                }
            }
        }
        if vars.contains(&"y")
            && let Some(l) = f.list("outliers")
        {
            for (i, o) in l.iter().enumerate() {
                for x in o {
                    add(panel_scale[f.panel[i]], *x);
                }
            }
        }
    }
    out
}

/// ggplot's per-geom `setup_data`: widths and the ymin/ymax a geom draws between.
fn setup_geom(geom: Geom, f: &mut Frame, params: &Params, x_res: f64, y_res: f64) {
    let n = f.n;
    let y = f.num("y").map(<[f64]>::to_vec);
    let x = f.num("x").map(<[f64]>::to_vec);
    let width_col = f.num("width").map(<[f64]>::to_vec);
    let half = |i: usize, default: f64| width_col.as_ref().map_or(default, |w| w[i]) / 2.0;
    match geom {
        Geom::Bar | Geom::Col | Geom::Histogram => {
            if !f.has("xmin")
                && let Some(x) = &x
            {
                let w = params.width.unwrap_or(0.9) * x_res;
                f.set_num("xmin", (0..n).map(|i| x[i] - half(i, w)).collect());
                f.set_num("xmax", (0..n).map(|i| x[i] + half(i, w)).collect());
            }
            if let Some(y) = &y {
                f.set_num("ymin", y.iter().map(|v| v.min(0.0)).collect());
                f.set_num("ymax", y.iter().map(|v| v.max(0.0)).collect());
            }
        }
        Geom::Area | Geom::Density => {
            if let Some(y) = &y {
                f.set_num("ymin", vec![0.0; n]);
                f.set_num("ymax", y.clone());
            }
        }
        Geom::Tile => {
            if let (Some(x), Some(y)) = (&x, &y) {
                let w = params.width.unwrap_or(1.0) * x_res;
                f.set_num("xmin", (0..n).map(|i| x[i] - w / 2.0).collect());
                f.set_num("xmax", (0..n).map(|i| x[i] + w / 2.0).collect());
                f.set_num("ymin", (0..n).map(|i| y[i] - y_res / 2.0).collect());
                f.set_num("ymax", (0..n).map(|i| y[i] + y_res / 2.0).collect());
            }
        }
        Geom::Boxplot | Geom::Violin | Geom::ErrorBar | Geom::Crossbar => {
            if let Some(x) = &x {
                let default = params.width.unwrap_or(if geom == Geom::ErrorBar { 0.5 } else { 0.9 }) * x_res;
                f.set_num("xmin", (0..n).map(|i| x[i] - half(i, default)).collect());
                f.set_num("xmax", (0..n).map(|i| x[i] + half(i, default)).collect());
                if !f.has("width") {
                    f.set_num("width", vec![default; n]);
                }
            }
        }
        _ => {}
    }
}

/// Reference-line layers have no data: one row per panel holding the intercept.
fn reference_frame(layer: &Layer, n_panels: usize) -> Frame {
    let mut f = Frame::new(n_panels);
    f.panel = (0..n_panels).collect();
    match layer.geom {
        Geom::HLine => f.set_num("y", vec![layer.params.yintercept; n_panels]),
        Geom::VLine => f.set_num("x", vec![layer.params.xintercept; n_panels]),
        _ => {}
    }
    f
}

pub fn build(spec: &PlotSpec, df: &DataFrame) -> Result<Built> {
    if let Some(ch) = spec.missing().first() {
        return Err(Error::MissingAes(ch.name()));
    }
    if spec.layers.is_empty() {
        return Err(Error::Unsupported("the plot has no layers"));
    }
    let (panel_of, panels, nrow, ncol) = facet_panels(spec, df)?;
    let n_panels = panels.len();
    let x_levels = discrete_levels(spec, df, Channel::X)?;
    let y_levels = discrete_levels(spec, df, Channel::Y)?;
    let x_scale_of: Vec<usize> = panels.iter().map(|p| p.x_scale).collect();
    let y_scale_of: Vec<usize> = panels.iter().map(|p| p.y_scale).collect();
    let nx = x_scale_of.iter().max().map_or(1, |m| m + 1);
    let ny = y_scale_of.iter().max().map_or(1, |m| m + 1);

    // 1. Raw layer frames.
    let mut raw: Vec<Frame> = Vec::new();
    for layer in &spec.layers {
        raw.push(if matches!(layer.geom, Geom::HLine | Geom::VLine | Geom::ABLine) {
            reference_frame(layer, n_panels)
        } else {
            layer_frame(spec, layer, df, &panel_of, &x_levels, &y_levels)?
        });
    }
    if raw.iter().zip(&spec.layers).all(|(f, l)| f.n == 0 && !matches!(l.geom, Geom::HLine | Geom::VLine | Geom::ABLine)) {
        return Err(Error::NoValidRows);
    }

    // 2. Scale ranges before stats, for stats that bin or evaluate over the scale (as ggplot does).
    let pre: Vec<&Frame> = raw.iter().collect();
    let pre_x = ranges(&pre, &X_VARS, &x_scale_of, nx);
    let pre_y = ranges(&pre, &Y_VARS, &y_scale_of, ny);
    let disc_range = |lv: &Option<Vec<String>>| lv.as_ref().map(|l| (1.0, l.len() as f64));
    let x_range = |p: usize| disc_range(&x_levels).or(pre_x[x_scale_of[p]]).unwrap_or((0.0, 1.0));
    let y_range = |p: usize| disc_range(&y_levels).or(pre_y[y_scale_of[p]]).unwrap_or((0.0, 1.0));

    // 3. Stats, geom setup, positions.
    let mut layers = Vec::new();
    for (layer, f) in spec.layers.iter().zip(raw) {
        let x_res = if x_levels.is_some() { 1.0 } else { f.num("x").map_or(1.0, |x| math::resolution(x, false)) };
        let ctx = StatCtx { geom: layer.geom, params: &layer.params, x_range: &x_range, y_range: &y_range, x_res };
        let mut out = stat::compute(layer.stat(), &f, &ctx);
        after_stat(layer, &mut out);
        let y_res = if y_levels.is_some() { 1.0 } else { out.num("y").map_or(1.0, |y| math::resolution(y, false)) };
        let x_res = if x_levels.is_some() { 1.0 } else { out.num("x").map_or(x_res, |x| math::resolution(x, false)) };
        setup_geom(layer.geom, &mut out, &layer.params, x_res, y_res);
        crate::position::adjust(layer.position, layer.geom, &mut out, &layer.params, x_res, y_res);
        layers.push(BuiltLayer { geom: layer.geom, params: layer.params.clone(), data: out });
    }

    // 4. Final position scales per panel.
    let frames: Vec<&Frame> = layers.iter().map(|l| &l.data).collect();
    let post_x = ranges(&frames, &X_VARS, &x_scale_of, nx);
    let post_y = ranges(&frames, &Y_VARS, &y_scale_of, ny);
    let (zx, zy) = match &spec.coord {
        Coord::Cartesian { xlim, ylim, .. } => (*xlim, *ylim),
        Coord::Polar { .. } => ((None, None), (None, None)),
    };
    // coord_polar: no expansion on either scale, except half a unit around a discrete angle.
    let polar_expand = |is_theta: bool, discrete: bool| match (&spec.coord, is_theta && discrete) {
        (Coord::Polar { .. }, true) => Some(0.5),
        (Coord::Polar { .. }, false) => Some(0.0),
        _ => None,
    };
    let theta_x = !matches!(spec.coord, Coord::Polar { theta: crate::spec::Theta::Y });
    let train = |lv: &Option<Vec<String>>, r: Option<(f64, f64)>, s: &crate::spec::PositionScale, zoom, is_theta: bool| {
        let mut s = s.clone();
        if let Some(e) = polar_expand(is_theta, lv.is_some()) {
            s.expand = Some(e);
        }
        match lv {
            Some(l) => scale::train_discrete(l.clone(), r, &s),
            None => scale::train_continuous(r, &s, zoom),
        }
    };
    let x_scales = post_x.iter().map(|r| train(&x_levels, *r, &spec.scales.x, zx, theta_x)).collect();
    let y_scales = post_y.iter().map(|r| train(&y_levels, *r, &spec.scales.y, zy, !theta_x)).collect();

    // 5. Non-position scales, trained across layers, then mapped onto the data.
    let aes = map_aesthetics(spec, &mut layers);

    let first = |ch: Channel| spec.layers.iter().find_map(|l| l.column(&spec.aes, ch));
    let computed_y = spec.layers.iter().find_map(|l| l.geom.computed_y(&l.params));
    let computed_x = spec.layers.iter().find_map(|l| l.geom.computed_x());
    let x_title = spec.labels.x.clone().or_else(|| computed_x.map(str::to_owned)).or_else(|| first(Channel::X).map(str::to_owned)).unwrap_or_default();
    let y_title = spec
        .labels
        .y
        .clone()
        .or_else(|| first(Channel::Y).filter(|_| computed_y.is_none() || spec.layers.iter().all(|l| l.geom.computed_y(&l.params).is_none())).map(str::to_owned))
        .or_else(|| computed_y.map(str::to_owned))
        .or_else(|| first(Channel::Y).map(str::to_owned))
        .unwrap_or_default();

    Ok(Built { layers, panels, nrow, ncol, x_scales, y_scales, aes, x_title, y_title })
}

/// Default after-stat mappings: 2D bins fill by count, geom_count sizes by n.
fn after_stat(layer: &Layer, f: &mut Frame) {
    match layer.geom {
        Geom::Bin2d if !f.has("fill") => {
            if let Some(c) = f.num("count").map(<[f64]>::to_vec) {
                f.set_num("fill", c);
            }
        }
        Geom::Count if !f.has("size") => {
            if let Some(c) = f.num("n").map(<[f64]>::to_vec) {
                f.set_num("size", c);
            }
        }
        _ => {}
    }
}

const AES_CHANNELS: [Channel; 6] = [Channel::Color, Channel::Fill, Channel::Alpha, Channel::Size, Channel::Shape, Channel::Linetype];

fn map_aesthetics(spec: &PlotSpec, layers: &mut [BuiltLayer]) -> BTreeMap<Channel, AesScale> {
    let mut out = BTreeMap::new();
    for ch in AES_CHANNELS {
        let name = var(ch);
        let mut levels: Vec<String> = Vec::new();
        let mut range: Option<(f64, f64)> = None;
        let mut any_cat = false;
        let mut any = false;
        for l in layers.iter() {
            match l.data.cols.get(name) {
                Some(Vals::Cat(v)) => {
                    any = true;
                    any_cat = true;
                    levels.extend(v.iter().cloned());
                }
                Some(Vals::Num(v)) => {
                    any = true;
                    for x in v.iter().filter(|x| x.is_finite()) {
                        range = Some(range.map_or((*x, *x), |(a, b)| (a.min(*x), b.max(*x))));
                    }
                }
                _ => {}
            }
        }
        if !any {
            continue;
        }
        let column_title = spec.layers.iter().find_map(|l| l.column(&spec.aes, ch)).map(str::to_owned);
        let computed = match ch {
            Channel::Fill if spec.layers.iter().any(|l| l.geom == Geom::Bin2d) => Some("count"),
            Channel::Size if spec.layers.iter().any(|l| l.geom == Geom::Count) => Some("n"),
            _ => None,
        };
        let title = spec.labels.legend(ch).map(str::to_owned).or(column_title).or(computed.map(str::to_owned)).unwrap_or_default();
        let palette = if ch == Channel::Fill { &spec.scales.fill } else { &spec.scales.color };
        let theme = &spec.theme;

        if any_cat {
            // Numbers on a discrete scale become text levels.
            for l in layers.iter_mut() {
                if let Some(Vals::Num(v)) = l.data.cols.get(name) {
                    let t: Vec<String> = v.iter().map(|x| scale::format_number(*x)).collect();
                    levels.extend(t.iter().cloned());
                    l.data.cols.insert(name, Vals::Cat(t));
                }
            }
            let numeric_levels = levels.iter().all(|s| s.parse::<f64>().is_ok());
            sort_levels(&mut levels, numeric_levels);
            levels.dedup();
            let values: Vec<String> = match ch {
                Channel::Color | Channel::Fill => palette::discrete(palette, theme, levels.len()),
                Channel::Shape => (0..levels.len()).map(|i| Shape::PALETTE[i % Shape::PALETTE.len()].name().to_owned()).collect(),
                Channel::Linetype => (0..levels.len()).map(|i| Linetype::PALETTE[i % Linetype::PALETTE.len()].name().to_owned()).collect(),
                // Discrete size/alpha: evenly spaced over the range.
                Channel::Size | Channel::Alpha => {
                    let (a, b) = if ch == Channel::Size { spec.scales.size_range } else { spec.scales.alpha_range };
                    let k = levels.len().max(2) - 1;
                    (0..levels.len()).map(|i| scale::format_number(a + (b - a) * i as f64 / k as f64)).collect()
                }
                _ => unreachable!(),
            };
            for l in layers.iter_mut() {
                if let Some(Vals::Cat(v)) = l.data.cols.get(name) {
                    let mapped: Vec<String> = v.iter().map(|s| values[levels.iter().position(|x| x == s).unwrap()].clone()).collect();
                    let col = if matches!(ch, Channel::Size | Channel::Alpha) {
                        Vals::Num(mapped.iter().map(|s| s.parse().unwrap_or(f64::NAN)).collect())
                    } else {
                        Vals::Cat(mapped)
                    };
                    l.data.cols.insert(name, col);
                }
            }
            out.insert(ch, AesScale::Discrete { title, levels, values });
        } else {
            let domain = scale::extent(range.into_iter().flat_map(|(a, b)| [a, b])).unwrap_or((0.0, 1.0));
            for l in layers.iter_mut() {
                let Some(Vals::Num(v)) = l.data.cols.get(name) else { continue };
                let mapped = match ch {
                    Channel::Color | Channel::Fill => Vals::Cat(v.iter().map(|x| palette::continuous(palette, theme, domain, *x)).collect()),
                    Channel::Alpha | Channel::Size => {
                        let (a, b) = if ch == Channel::Size { spec.scales.size_range } else { spec.scales.alpha_range };
                        Vals::Num(v.iter().map(|x| continuous_num(ch, domain, (a, b), *x)).collect())
                    }
                    _ => continue,
                };
                l.data.cols.insert(name, mapped);
            }
            out.insert(ch, AesScale::Continuous { title, domain });
        }
    }
    out
}

/// Maps a value onto a size (area-proportional, like `scale_size`) or alpha range.
pub fn continuous_num(ch: Channel, domain: (f64, f64), (a, b): (f64, f64), x: f64) -> f64 {
    let t = ((x - domain.0) / (domain.1 - domain.0)).clamp(0.0, 1.0);
    if ch == Channel::Size { a + (b - a) * t.sqrt() } else { a + (b - a) * t }
}
