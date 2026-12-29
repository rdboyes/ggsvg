//! TidierPlots (Julia), version 1.1 or later. It draws with Makie, where sizes are in pixels.

use super::*;
use crate::draw::{self, PT};
use crate::palette::BREWER;
use crate::theme::LegendPosition;

struct Writer<'a> {
    c: &'a Chart<'a>,
    notes: Vec<String>,
    /// Columns that are mapped for the whole plot.
    shared: Vec<(Channel, &'a str)>,
    /// Numeric columns that are also needed as text.
    texts: Vec<&'a str>,
}

pub fn write(c: &Chart) -> Code {
    let mut w = Writer { c, notes: vec![], shared: vec![], texts: vec![] };
    let layers: Vec<&Layer> = c.spec.layers.iter().filter(|l| !is_reference(l.geom)).collect();
    for (ch, col) in c.spec.aes.mapped() {
        // Mappings can't be turned off in a layer, so only the ones that every layer has are shared.
        let same = |l: &&Layer| c.column(l, ch) == Some(col) && !(l.geom == Geom::Qq && ch == Channel::Y);
        if !layers.is_empty() && layers.iter().all(same) && ch != Channel::Weight {
            w.shared.push((ch, col));
        }
    }
    let mut args = vec!["data".to_owned()];
    let shared: Vec<String> = w.shared.clone().into_iter().map(|(ch, col)| w.mapped(ch.name(), ch, col)).collect();
    if !shared.is_empty() {
        args.push(call("aes", &shared, 4));
    }
    let mut parts = vec![call("ggplot", &args, 4)];
    for l in &c.spec.layers {
        parts.push(w.layer(l));
    }
    parts.extend(w.positions());
    for ch in LEGENDS {
        parts.extend(w.scale(ch));
        if c.mixed(ch) {
            add_note(&mut w.notes, format!("Layers use different columns for {}. TidierPlots starts again with the first one in each layer.", ch.name()));
        }
    }
    if c.built.aes.contains_key(&Channel::Alpha) {
        add_note(&mut w.notes, "TidierPlots has no legend for alpha.");
    }
    parts.extend(w.coord());
    parts.extend(w.facet());
    parts.push(w.labels());
    if c.built.aes.keys().any(|ch| *ch != Channel::Alpha) && c.spec.theme.legend != LegendPosition::Right {
        parts.push(format!("theme(legend_position={})", str(c.spec.theme.legend.name())));
    }
    parts.push(w.theme());
    w.finish(&parts)
}

fn str(s: &str) -> String {
    quote(s, Language::Julia)
}

fn list(items: &[String]) -> String {
    let s = call("", items, 4);
    format!("[{}]", &s[1..s.len() - 1])
}

fn strings(items: &[String]) -> String {
    list(&items.iter().map(|s| str(s)).collect::<Vec<_>>())
}

fn limits(l: Limits) -> String {
    let one = |v: Option<f64>| v.map_or("nothing".to_owned(), num);
    format!("({}, {})", one(l.0), one(l.1))
}

fn line(linewidth: f64) -> String {
    size(linewidth * PT)
}

/// Marker size with the same diameter as in the app. Makie's circles are 0.7 times as wide as their size.
fn point(s: f64) -> f64 {
    2.0 * draw::point_radius(s) / 0.7
}

/// The name of the text version of a numeric column.
fn text_name(col: &str) -> String {
    format!("{col} (text)")
}

impl<'a> Writer<'a> {
    fn mapped(&mut self, name: &str, ch: Channel, col: &'a str) -> String {
        if !self.c.as_text(ch, col) {
            return format!("{name}={}", str(col));
        }
        if !self.texts.contains(&col) {
            self.texts.push(col);
        }
        format!("{name}={}", str(&text_name(col)))
    }

    fn layer_aes(&mut self, l: &'a Layer) -> Vec<String> {
        let mut out = vec![];
        for ch in Channel::ALL {
            let Some(col) = self.c.column(l, ch) else { continue };
            if ch == Channel::Weight && l.geom != Geom::Bar {
                add_note(&mut self.notes, format!("TidierPlots can't weight {}, so the weights are left out.", plural(l.geom)));
                continue;
            }
            if self.shared.iter().any(|(c, _)| *c == ch) {
                continue;
            }
            let name = if l.geom == Geom::Qq && ch == Channel::Y { "sample" } else { ch.name() };
            out.push(self.mapped(name, ch, col));
        }
        out
    }

    fn position(&self, l: &'a Layer) -> Option<String> {
        let p = &l.params;
        let bars = matches!(l.geom, Geom::Bar | Geom::Col | Geom::Histogram | Geom::Boxplot | Geom::Violin);
        match l.position {
            Position::Dodge if !bars && p.dodge_width.is_some() => {
                Some(format!("position=position_dodge(width={})", num(p.dodge_width.unwrap_or(0.9))))
            }
            Position::Jitter if l.geom != Geom::Jitter => Some(format!("position=position_jitter({})", jitter(l).join(", "))),
            Position::Nudge => Some(format!("position=position_nudge(x={}, y={})", num(p.nudge_x), num(p.nudge_y))),
            pos if pos == l.geom.default_position() => None,
            pos => Some(format!("position=\"{}\"", pos.name())),
        }
    }

    fn layer(&mut self, l: &'a Layer) -> String {
        let c = self.c;
        let p = &l.params;
        let look = draw::defaults(l.geom, p, &c.spec.theme);
        let mut args = vec![];
        let aes = self.layer_aes(l);
        if !aes.is_empty() {
            args.push(call("aes", &aes, 4));
        }
        let free = |ch: Channel| c.column(l, ch).is_none();
        let name = match l.geom {
            Geom::Point => "geom_point",
            Geom::Jitter if l.position == Position::Jitter => "geom_jitter",
            Geom::Jitter => "geom_point",
            Geom::Count => "geom_count",
            Geom::Line => "geom_line",
            Geom::Path => "geom_path",
            Geom::Step => "geom_step",
            Geom::Area => "geom_area",
            Geom::Ribbon => "geom_ribbon",
            Geom::Bar => "geom_bar",
            Geom::Col => "geom_col",
            Geom::Histogram => "geom_histogram",
            Geom::Freqpoly => "geom_freqpoly",
            Geom::Density => "geom_density",
            Geom::Boxplot => "geom_boxplot",
            Geom::Violin => "geom_violin",
            Geom::Smooth => "geom_smooth",
            Geom::Text => "geom_text",
            Geom::Label => "geom_label",
            Geom::Tile => "geom_tile",
            Geom::Rect => "geom_rect",
            Geom::Bin2d => "geom_bin_2d",
            Geom::Segment => "geom_segment",
            Geom::HLine => "geom_hline",
            Geom::VLine => "geom_vline",
            Geom::ABLine => "geom_abline",
            Geom::ErrorBar => "geom_errorbar",
            Geom::LineRange => "geom_linerange",
            Geom::PointRange => "geom_pointrange",
            Geom::Crossbar => "geom_crossbar",
            Geom::Rug => "geom_rug",
            Geom::Qq => "geom_qq",
            Geom::Ecdf => "stat_ecdf",
        };

        match l.geom {
            Geom::HLine => args.push(format!("yintercept={}", num(p.yintercept))),
            Geom::VLine => args.push(format!("xintercept={}", num(p.xintercept))),
            Geom::ABLine => args.push(format!("slope={}, intercept={}", num(p.slope), num(p.intercept))),
            Geom::Jitter if name == "geom_jitter" => args.extend(jitter(l)),
            Geom::Step => args.push("direction=\"hv\"".into()),
            Geom::Histogram | Geom::Freqpoly => {
                match p.binwidth {
                    Some(w) => args.push(format!("binwidth={}", num(w))),
                    None => {
                        args.push(format!("bins={}", p.bins));
                        args.extend(c.bin_width(l).map(|w| format!("boundary={}", num(w / 2.0))));
                    }
                }
                if p.bin_y == BinY::Density {
                    args.push("normalization=:pdf".into());
                }
            }
            Geom::Bin2d => args.push(match p.binwidth {
                Some(w) => format!("binwidth=({0}, {0})", num(w)),
                None => format!("bins={}", p.bins),
            }),
            Geom::Violin => {
                args.push(format!("trim={}", p.trim));
                if p.width.is_some() {
                    args.push(format!("width={}", num(c.width(l))));
                }
            }
            Geom::Smooth => {
                let lm = c.method(l) == SmoothMethod::Lm;
                args.push(format!("method=\"{}\"", if lm { "lm" } else { "loess" }));
                if !lm {
                    args.push(format!("span={}", num(p.span)));
                }
                args.push(format!("se={}", p.se));
                if p.se && p.level != 0.95 {
                    args.push(format!("level={}", num(p.level)));
                }
            }
            Geom::Boxplot => {
                args.push(format!("width={}", num(c.width(l))));
                if p.coef != 1.5 {
                    args.push(format!("coef={}", num(p.coef)));
                }
                if !p.outliers {
                    args.push("outliers=false".into());
                }
            }
            Geom::Bar | Geom::Col | Geom::ErrorBar | Geom::Crossbar | Geom::Tile => args.push(format!("width={}", num(c.width(l)))),
            Geom::Rug if p.rug_length != 0.03 => args.push(format!("length={}", num(p.rug_length))),
            _ => {}
        }
        if p.adjust != 1.0 && matches!(l.geom, Geom::Density | Geom::Violin) {
            add_note(&mut self.notes, "TidierPlots can't change the smoothness of densities, so the default is used.");
        }
        if l.geom == Geom::Density {
            add_note(&mut self.notes, "TidierPlots continues densities past the ends of the data.");
        }
        args.extend(self.position(l));

        let filled = matches!(
            l.geom,
            Geom::Area | Geom::Bar | Geom::Col | Geom::Histogram | Geom::Density | Geom::Boxplot | Geom::Violin | Geom::Tile | Geom::Rect | Geom::Bin2d | Geom::Crossbar
        );
        let points = matches!(l.geom, Geom::Point | Geom::Jitter | Geom::Count | Geom::Qq);
        let words = matches!(l.geom, Geom::Text | Geom::Label);
        let outline = look.color.is_some() || !free(Channel::Color);
        if l.geom == Geom::Ribbon && outline {
            add_note(&mut self.notes, "TidierPlots draws ribbons without an outline.");
        } else if free(Channel::Color)
            && let Some(v) = &look.color
        {
            args.push(format!("color={}", str(v)));
        }
        if l.geom.uses(Channel::Fill) && free(Channel::Fill) && l.geom != Geom::Bin2d {
            match &look.fill {
                Some(v) => args.push(format!("fill={}", str(v))),
                None if filled => args.push("fill=\"transparent\"".into()),
                None => {}
            }
        }
        // The default for smooths is another one.
        let alpha = if l.geom == Geom::Smooth && p.se { look.alpha } else { p.alpha };
        if let Some(a) = alpha
            && free(Channel::Alpha)
        {
            args.push(format!("alpha={}", num(a)));
        }
        if free(Channel::Size) && l.geom != Geom::Count && (points || words || l.geom == Geom::PointRange) {
            let v = match l.geom {
                Geom::PointRange => point(look.size * 4.0),
                _ if words => look.size * PT,
                _ => point(look.size),
            };
            args.push(format!("size={}", size(v)));
        }
        if filled && l.geom != Geom::Crossbar && outline {
            args.push(format!("strokewidth={}", line(look.linewidth)));
            if l.geom == Geom::Boxplot {
                args.push(format!("medianlinewidth={}", line(look.linewidth * 2.0)));
            }
        } else if !points && !words && l.geom != Geom::Ribbon && outline {
            args.push(format!("linewidth={}", line(look.linewidth)));
        }
        if let Some(s) = p.shape
            && l.geom.uses(Channel::Shape)
            && free(Channel::Shape)
        {
            args.push(format!("shape={}", shape(s)));
        }
        if let Some(t) = p.linetype
            && l.geom.uses(Channel::Linetype)
            && free(Channel::Linetype)
        {
            args.push(format!("linetype=\"{}\"", t.name()));
        }
        call(name, &args, 4)
    }

    fn positions(&mut self) -> Vec<String> {
        let c = self.c;
        let mut out = vec![];
        let polar = matches!(c.spec.coord, Coord::Polar { .. });
        for (axis, s, built) in [("x", &c.spec.scales.x, &c.built.x_scales[0]), ("y", &c.spec.scales.y, &c.built.y_scales[0])] {
            let mut args = vec![];
            if built.is_discrete() {
                if s.expand.is_some() {
                    add_note(&mut self.notes, "The space at the ends of axes with text is left out.");
                }
                // Only bars and boxes get space around them, so points would be on the edge.
                let wide = c.spec.layers.iter().any(|l| {
                    matches!(l.geom, Geom::Bar | Geom::Col | Geom::Boxplot | Geom::Violin | Geom::Tile | Geom::Crossbar | Geom::ErrorBar)
                });
                if !wide && !polar {
                    out.push(format!("scale_{axis}_continuous(limits=(0.4, {}))", num(built.breaks.len() as f64 + 0.6)));
                }
                continue;
            }
            if is_set(s.limits) {
                args.push(format!("limits={}", limits(s.limits)));
            }
            // Makie would label a logarithmic axis with powers such as 10^1.65.
            if s.n_breaks != 5 || s.transform == Transform::Log10 {
                args.push(format!("n_breaks={}", s.n_breaks));
            }
            if let Some(e) = s.expand {
                args.push(format!("expand={}", num(e)));
            }
            if built.breaks.iter().any(|b| s.transform.inverse(*b).abs() >= 1e5 - 1.0) {
                args.push("labels=label_number(precision=0, comma_mark=\"\")".into());
            }
            let kind = match s.transform {
                Transform::Identity => "continuous",
                Transform::Log10 => "log10",
                Transform::Sqrt => "sqrt",
                Transform::Reverse => "reverse",
            };
            if !args.is_empty() || s.transform != Transform::Identity {
                out.push(call(&format!("scale_{axis}_{kind}"), &args, 4));
            }
        }
        out
    }

    fn scale(&self, ch: Channel) -> Option<String> {
        let spec = self.c.spec;
        let name = ch.name();
        let scale = self.c.built.aes.get(&ch)?;
        let f = |kind: &str, args: &[String]| Some(call(&format!("scale_{name}_{kind}"), args, 4));
        let palette = if ch == Channel::Fill { &spec.scales.fill } else { &spec.scales.color };
        match (ch, scale) {
            (Channel::Color | Channel::Fill, AesScale::Discrete { levels, values, .. }) => match palette {
                Palette::Viridis("viridis") => f("viridis_d", &[]),
                Palette::Viridis(o) => f("viridis_d", &[format!("option=\"{o}\"")]),
                Palette::Brewer(b) if BREWER.iter().any(|(n, kind, cols)| n == b && *kind == "qual" && levels.len() <= cols.len()) => {
                    f("brewer", &[format!("palette=\"{b}\"")])
                }
                _ => f("manual", &[format!("values={}", strings(values))]),
            },
            (Channel::Color | Channel::Fill, AesScale::Continuous { .. }) => {
                let gradient = |colors: &[String]| f("gradientn", &[format!("colors={}", strings(colors))]);
                match palette {
                    Palette::Hue => gradient(&["#132b43".into(), "#56b1f7".into()]),
                    Palette::Viridis("viridis") => f("viridis_c", &[]),
                    Palette::Viridis(o) => f("viridis_c", &[format!("option=\"{o}\"")]),
                    Palette::Brewer(b) => match BREWER.iter().find(|(n, _, _)| n == b) {
                        Some((_, "qual", cols)) => gradient(&cols.iter().map(|s| s.to_string()).collect::<Vec<_>>()),
                        _ => f("distiller", &[format!("palette=\"{b}\""), "direction=1".into()]),
                    },
                    Palette::Gradient { low, high } => f("gradient", &[format!("low={}", str(low)), format!("high={}", str(high))]),
                    Palette::Gradient2 { low, mid, high, midpoint } => f(
                        "gradient2",
                        &[
                            format!("low={}", str(low)),
                            format!("mid={}", str(mid)),
                            format!("high={}", str(high)),
                            format!("midpoint={}", num(*midpoint)),
                        ],
                    ),
                    Palette::Manual(v) if !v.is_empty() => gradient(v),
                    Palette::Theme | Palette::Manual(_) => gradient(&spec.theme.gradient),
                }
            }
            (Channel::Size, _) => {
                let (a, b) = spec.scales.size_range;
                let words = !spec.layers.iter().any(|l| l.geom == Geom::Count)
                    && spec.layers.iter().filter(|l| self.c.column(l, ch).is_some()).all(|l| matches!(l.geom, Geom::Text | Geom::Label));
                let s = |v: f64| size(if words { v * PT } else { point(v) });
                Some(format!("scale_size(range=({}, {}), area=true)", s(a), s(b)))
            }
            (Channel::Alpha, _) => {
                let (a, b) = spec.scales.alpha_range;
                Some(format!("scale_alpha(range=({}, {}))", num(a), num(b)))
            }
            (Channel::Shape, AesScale::Discrete { values, .. }) => {
                let v: Vec<String> = values.iter().filter_map(|s| draw::shape_by_name(s)).map(shape).collect();
                Some(call("scale_shape", &[format!("values={}", list(&v))], 4))
            }
            (Channel::Linetype, AesScale::Discrete { values, .. }) => {
                let v: Vec<String> = values.iter().map(|s| str(s)).collect();
                Some(call("scale_linetype", &[format!("values={}", list(&v))], 4))
            }
            _ => None,
        }
    }

    fn coord(&mut self) -> Option<String> {
        let mut args = vec![];
        let (xlim, ylim) = self.c.zoom();
        for (k, l) in [("xlim", xlim), ("ylim", ylim)] {
            if is_set(l) {
                args.push(format!("{k}={}", limits(l)));
            }
        }
        match self.c.spec.coord {
            Coord::Polar { theta } => {
                if let Some(l) = self.c.spec.layers.iter().find(|l| !round(l.geom)) {
                    add_note(
                        &mut self.notes,
                        format!("TidierPlots can't draw {} with polar coordinates, so this chart has straight axes.", plural(l.geom)),
                    );
                    return None;
                }
                Some(format!("coord_polar(theta=\"{}\")", if theta == Theta::X { "x" } else { "y" }))
            }
            Coord::Cartesian { flip: true, ratio, .. } => {
                if ratio.is_some() {
                    add_note(&mut self.notes, "TidierPlots can't fix the aspect ratio of swapped axes, so the ratio is left out.");
                }
                Some(call("coord_flip", &args, 4))
            }
            Coord::Cartesian { ratio: Some(r), .. } => {
                args.insert(0, format!("ratio={}", num(r)));
                Some(call("coord_fixed", &args, 4))
            }
            _ if args.is_empty() => None,
            _ => Some(call("coord_cartesian", &args, 4)),
        }
    }

    fn facet(&self) -> Option<String> {
        let scales = |s: &FacetScales| (*s != FacetScales::Fixed).then(|| format!("scales=\"{}\"", s.name().replace(' ', "_")));
        match &self.c.spec.facet {
            Facet::Wrap { column, scales: s, .. } => {
                let mut args = vec![str(column), format!("ncol={}", self.c.built.ncol)];
                args.extend(scales(s));
                Some(call("facet_wrap", &args, 4))
            }
            Facet::None | Facet::Grid { rows: None, cols: None, .. } => None,
            Facet::Grid { rows, cols, scales: s } => {
                let mut args: Vec<String> = vec![];
                args.extend(rows.as_ref().map(|r| format!("rows={}", str(r))));
                args.extend(cols.as_ref().map(|r| format!("cols={}", str(r))));
                args.extend(scales(s));
                Some(call("facet_grid", &args, 4))
            }
        }
    }

    fn labels(&self) -> String {
        let l = &self.c.spec.labels;
        let mut args = vec![];
        for (k, v) in [("title", &l.title), ("subtitle", &l.subtitle)] {
            if !v.is_empty() {
                args.push(format!("{k}={}", str(v)));
            }
        }
        args.push(format!("x={}", str(&self.c.built.x_title)));
        args.push(format!("y={}", str(&self.c.built.y_title)));
        for ch in LEGENDS {
            if let Some(t) = self.c.legend_title(ch) {
                args.push(format!("{}={}", ch.name(), str(t)));
            }
        }
        if !l.caption.is_empty() {
            args.push(format!("caption={}", str(&l.caption)));
        }
        call("labs", &args, 4)
    }

    fn theme(&self) -> String {
        let t = &self.c.spec.theme;
        let fs = t.font_size;
        let labels = &self.c.spec.labels;
        let color = |k: &str, v: &str| format!("{k}={}", str(v));
        let mut axis = vec![color("backgroundcolor", &t.panel_background)];
        for (side, on) in [("x", t.grid_x), ("y", t.grid_y)] {
            match &t.grid {
                Some(g) if on => axis.push(color(&format!("{side}gridcolor"), g)),
                _ => axis.push(format!("{side}gridvisible=false")),
            }
        }
        let (near, far) = if t.y_axis_right { ("right", "left") } else { ("left", "right") };
        let line = t.axis_line.as_ref();
        for (side, shown) in [("bottom", line), (near, line.filter(|_| t.y_axis_line)), ("top", None), (far, None)] {
            match shown.or(t.panel_border.as_ref()) {
                Some(c) => axis.push(color(&format!("{side}spinecolor"), c)),
                None => axis.push(format!("{side}spinevisible=false")),
            }
        }
        axis.push(format!("spinewidth={}", size(if line.is_some() { t.axis_line_width } else { 1.0 })));
        for side in ["x", "y"] {
            match line {
                Some(c) if t.ticks => {
                    axis.push(color(&format!("{side}tickcolor"), c));
                    axis.push(format!("{side}ticksize=4"));
                }
                _ => axis.push(format!("{side}ticksvisible=false")),
            }
        }
        if t.y_axis_right {
            axis.push("yaxisposition=:right".into());
        }
        for side in ["x", "y"] {
            axis.push(format!("{side}ticklabelsize={}", size(fs)));
            axis.push(color(&format!("{side}ticklabelcolor"), &t.subtle_text));
            axis.push(format!("{side}labelsize={}", size(fs * 1.05)));
            axis.push(color(&format!("{side}labelcolor"), &t.text));
        }
        if !labels.title.is_empty() || !labels.subtitle.is_empty() {
            axis.push("titlealign=:left".into());
        }
        if !labels.title.is_empty() {
            axis.push(format!("titlesize={}", size(fs * t.title_scale)));
            axis.push(color("titlecolor", &t.text));
            axis.push(format!("titlefont=:{}", if t.title_bold { "bold" } else { "regular" }));
        }
        if !labels.subtitle.is_empty() {
            axis.push(format!("subtitlesize={}", size(fs * 1.05)));
        }
        if !labels.subtitle.is_empty() || !labels.caption.is_empty() {
            axis.push(color("subtitlecolor", &t.subtle_text));
        }
        let mut args = vec![
            format!("size=({}, {})", size(self.c.spec.width), size(self.c.spec.height)),
            color("backgroundcolor", &t.background),
            tuple("Axis", &axis),
        ];
        let continuous = |ch: Channel| matches!(self.c.built.aes.get(&ch), Some(AesScale::Continuous { .. }));
        let bar = continuous(Channel::Color) || continuous(Channel::Fill);
        let n_bars = usize::from(continuous(Channel::Color)) + usize::from(continuous(Channel::Fill));
        if self.c.built.aes.len() > n_bars {
            args.push(tuple(
                "Legend",
                &[
                    "framevisible=false".into(),
                    "backgroundcolor=:transparent".into(),
                    "titlefont=:regular".into(),
                    format!("titlesize={}", size(fs)),
                    color("titlecolor", &t.text),
                    format!("labelsize={}", size(fs * 0.9)),
                    color("labelcolor", &t.subtle_text),
                ],
            ));
        }
        if bar {
            args.push(tuple(
                "Colorbar",
                &[
                    format!("labelsize={}", size(fs)),
                    color("labelcolor", &t.text),
                    format!("ticklabelsize={}", size(fs * 0.9)),
                    color("ticklabelcolor", &t.subtle_text),
                    "spinewidth=0".into(),
                    "ticksvisible=false".into(),
                ],
            ));
        }
        if self.c.spec.facet != Facet::None {
            args.push(tuple("Label", &[format!("fontsize={}", size(fs * 0.9)), color("color", &t.text)]));
            args.push(tuple("Box", &[color("color", strip_color(t)), "strokevisible=false".into()]));
        }
        call("Attributes", &args, 4)
    }

    fn read(&mut self) -> String {
        let used = self.c.used();
        let renamed = |i: usize, c: &Column| c.name == format!("column {}", i + 1);
        let mut types = vec![];
        for (i, c) in &used {
            if !c.is_numeric() {
                let key = if renamed(*i, c) { format!("{}", i + 1) } else { str(&c.name) };
                types.push(format!("{key} => String"));
            }
        }
        // Keys of one kind only: numbers work for every column.
        if types.iter().any(|t| !t.starts_with('"')) {
            types = used.iter().filter(|(_, c)| !c.is_numeric()).map(|(i, _)| format!("{} => String", i + 1)).collect();
        }
        let mut args = vec![str(self.c.csv), "DataFrame".into()];
        if !types.is_empty() {
            args.push(format!("types={}", call("Dict", &types, 4)));
        }
        args.push("stripwhitespace=true".into());
        let mut out = format!("data = {}\n", call("CSV.read", &args, 4));
        for (i, c) in &used {
            if renamed(*i, c) {
                out += &format!("rename!(data, {} => {})\n", i + 1, str(&c.name));
            }
        }
        let mut missing = vec![];
        for (_, c) in &used {
            let n = str(&c.name);
            match &c.data {
                ColumnData::Text(v) if v.iter().any(String::is_empty) => {
                    out += &format!("data[!, {n}] = coalesce.(data[!, {n}], \"NA\")\n");
                }
                ColumnData::Numeric(v) if v.iter().any(|x| !x.is_finite()) => missing.push(c.name.as_str()),
                _ => {}
            }
        }
        if !missing.is_empty() {
            let v: Vec<String> = missing.iter().map(|c| str(c)).collect();
            out += &format!("dropmissing!(data, {})\n", list(&v));
            let all = |col: &&str| {
                self.c.spec.layers.iter().filter(|l| !is_reference(l.geom)).all(|l| Channel::ALL.into_iter().any(|ch| self.c.column(l, ch) == Some(*col)))
            };
            if !missing.iter().all(all) {
                add_note(&mut self.notes, "Rows with an empty cell are left out of every layer, also the ones that don't use that cell.");
            }
        }
        for col in &self.texts {
            out += &format!("data[!, {}] = string.(data[!, {}])\n", str(&text_name(col)), str(col));
        }
        out
    }

    fn finish(mut self, parts: &[String]) -> Code {
        let data = self.read();
        let mut text = String::new();
        if !self.notes.is_empty() {
            text += &format!("# Differences from the original chart:\n{}\n", comments(&self.notes));
        }
        text += "using CSV, DataFrames\nusing TidierPlots # version 1.1 or later\nusing CairoMakie: Attributes\n";
        text += &format!("\n# Change the path if you share this script\n{data}\n");
        text += &format!("chart = {} +\n", parts[0]);
        text += &indent(&parts[1..].join(" +\n"), 4);
        text += &format!(
            "\n\ndisplay(chart)\n# ggsave(\"chart.png\", chart, width={}, height={}, scale=4)\n",
            size(self.c.spec.width),
            size(self.c.spec.height)
        );
        Code { text, notes: self.notes }
    }
}

fn tuple(name: &str, items: &[String]) -> String {
    call(&format!("{name}="), items, 4).replacen("(\n", "(;\n", 1).replacen(&format!("{name}=({}", items[0]), &format!("{name}=(; {}", items[0]), 1)
}

fn jitter(l: &Layer) -> Vec<String> {
    [("width", l.params.jitter_width), ("height", l.params.jitter_height)]
        .into_iter()
        .filter_map(|(k, v)| v.map(|v| format!("{k}={}", num(v))))
        .collect()
}

fn shape(s: Shape) -> String {
    str(match s {
        Shape::OpenCircle => "circle open",
        Shape::OpenTriangle => "triangle open",
        Shape::OpenSquare => "square open",
        s => s.name(),
    })
}

/// Whether TidierPlots can draw a geom with polar coordinates.
fn round(g: Geom) -> bool {
    use Geom::*;
    !matches!(g, Boxplot | Violin | ErrorBar | Density | VLine | ABLine | Rug | Smooth | PointRange | LineRange | Crossbar)
}

fn plural(g: Geom) -> &'static str {
    use Geom::*;
    match g {
        Point | Jitter | Count | Qq => "points",
        Line | Path | Step | Smooth | Ecdf | Freqpoly => "lines",
        Area => "areas",
        Ribbon => "ribbons",
        Bar | Col => "bars",
        Histogram => "histograms",
        Density => "densities",
        Boxplot => "box plots",
        Violin => "violins",
        Text | Label => "text",
        Tile | Rect | Bin2d => "tiles",
        Segment | HLine | VLine | ABLine => "reference lines",
        ErrorBar => "error bars",
        LineRange | PointRange => "ranges",
        Crossbar => "crossbars",
        Rug => "rugs",
    }
}
