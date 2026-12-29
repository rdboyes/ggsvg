//! ggplot2 (R) and plotnine (Python). Both use the same grammar, so one writer covers both.

use super::*;
use crate::draw::{self, PT};
use crate::palette::BREWER;
use crate::theme::LegendPosition;

/// ggplot2 measures lines in 1/96 inch and everything else in 1/72 inch.
const R_LINE: f64 = 96.0 / 72.0;
/// Size of 1 in plotnine, in points.
const PY: f64 = 1.772_453_85;

struct Writer<'a> {
    c: &'a Chart<'a>,
    py: bool,
    notes: Vec<String>,
    /// Extra names to import from mizani.
    imports: Vec<&'static str>,
    /// Columns that are mapped for the whole plot.
    shared: Vec<(Channel, &'a str)>,
}

pub fn write(c: &Chart, py: bool) -> Code {
    let mut w = Writer { c, py, notes: vec![], imports: vec![], shared: vec![] };
    for (ch, col) in c.spec.aes.mapped() {
        let inherited = |l: &Layer| !is_reference(l.geom) && l.geom.uses(ch) && *l.aes.get(ch) == LayerMapping::Inherit;
        // Q–Q plots have the column on another aesthetic.
        // plotnine can't turn a mapping off and set a constant, so these are written for each layer.
        let everywhere = || c.spec.layers.iter().all(|l| is_reference(l.geom) || c.column(l, ch) == Some(col));
        let bins = c.spec.layers.iter().any(|l| l.geom == Geom::Bin2d) && ch == Channel::Fill;
        if py && LEGENDS.contains(&ch) && (bins || !everywhere()) {
            continue;
        }
        if c.spec.layers.iter().any(|l| inherited(l) && !(l.geom == Geom::Qq && ch == Channel::Y)) {
            w.shared.push((ch, col));
        }
    }
    let mut parts = vec![call("ggplot", &w.plot_args(), w.step())];
    for l in &c.spec.layers {
        parts.push(w.layer(l));
    }
    parts.extend(w.scales());
    parts.extend(w.coord());
    parts.extend(w.facet());
    parts.push(w.labels());
    parts.push(format!("theme_minimal({})", w.arg("base_size", size(c.spec.theme.font_size))));
    parts.push(w.theme());
    w.finish(&parts)
}

impl<'a> Writer<'a> {
    fn step(&self) -> usize {
        if self.py { 4 } else { 2 }
    }

    fn language(&self) -> Language {
        if self.py { Language::Python } else { Language::R }
    }

    fn name(&self, r: &'static str, py: &'static str) -> &'static str {
        if self.py { py } else { r }
    }

    fn arg(&self, name: &str, value: impl std::fmt::Display) -> String {
        if self.py { format!("{name}={value}") } else { format!("{name} = {value}") }
    }

    fn str(&self, s: &str) -> String {
        quote(s, self.language())
    }

    fn bool(&self, b: bool) -> &'static str {
        match (self.py, b) {
            (false, true) => "TRUE",
            (false, false) => "FALSE",
            (true, true) => "True",
            (true, false) => "False",
        }
    }

    fn list(&self, items: &[String]) -> String {
        if self.py { call_list(items) } else { call("c", items, 2) }
    }

    fn strings(&self, items: &[String]) -> String {
        self.list(&items.iter().map(|s| self.str(s)).collect::<Vec<_>>())
    }

    /// A pair of limits, where either can be missing.
    fn limits(&self, l: Limits) -> String {
        let one = |v: Option<f64>| v.map_or(self.name("NA", "None").to_owned(), num);
        if self.py { format!("({}, {})", one(l.0), one(l.1)) } else { format!("c({}, {})", one(l.0), one(l.1)) }
    }

    fn line(&self, linewidth: f64) -> String {
        size(if self.py { linewidth * PT / PY } else { linewidth * R_LINE })
    }

    fn line_name(&self) -> &'static str {
        self.name("linewidth", "size")
    }

    /// Point size with the same diameter as in the app.
    fn point(&self, s: f64) -> f64 {
        if self.py { ((2.0 * draw::point_radius(s) - PY) / PY).max(0.1) } else { s }
    }

    fn text_size(&self, s: f64) -> f64 {
        if self.py { s * PT } else { s }
    }

    /// A column in R code.
    fn symbol(name: &str) -> String {
        const RESERVED: [&str; 12] = ["if", "else", "repeat", "while", "function", "for", "next", "break", "TRUE", "FALSE", "NULL", "NA"];
        let ok = name.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
            && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
            && !RESERVED.contains(&name)
            && !["in", "Inf", "NaN"].contains(&name);
        if ok { name.to_owned() } else { format!("`{}`", name.replace('\\', "\\\\").replace('`', "\\`")) }
    }

    fn mapped(&self, ch: Channel, col: &str) -> String {
        let v = match (self.py, self.c.as_text(ch, col)) {
            (false, false) => Self::symbol(col),
            (false, true) => format!("factor({})", Self::symbol(col)),
            (true, false) => self.str(col),
            // The expression is evaluated with the columns of the data as names.
            (true, true) if col.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => self.str(&format!("factor({col})")),
            (true, true) => self.str(&format!("factor(Q({}))", self.str(col).replace('"', "'"))),
        };
        self.arg(ch.name(), v)
    }

    fn after_stat(&self, ch: &str, var: &str) -> String {
        self.arg(ch, if self.py { format!("after_stat(\"{var}\")") } else { format!("after_stat({var})") })
    }

    fn plot_args(&self) -> Vec<String> {
        let mut args = vec!["data".to_owned()];
        if !self.shared.is_empty() {
            args.push(call("aes", &self.shared.iter().map(|(ch, col)| self.mapped(*ch, col)).collect::<Vec<_>>(), self.step()));
        }
        args
    }

    /// The mappings of a layer that differ from the plot's.
    fn layer_aes(&self, l: &'a Layer) -> Vec<String> {
        let mut out = vec![];
        if is_reference(l.geom) {
            return out;
        }
        let shared = |ch: Channel| self.shared.iter().find(|(c, _)| *c == ch).map(|(_, col)| *col);
        for ch in Channel::ALL {
            let own = self.c.column(l, ch).filter(|_| !(self.py && l.geom == Geom::Bin2d && ch == Channel::Fill));
            if l.geom == Geom::Qq && ch == Channel::Y {
                out.push(self.arg("sample", own.map(|c| if self.py { self.str(c) } else { Self::symbol(c) }).unwrap_or_default()));
                if shared(ch).is_some() {
                    out.push(if self.py { "y=None".into() } else { self.after_stat("y", "sample") });
                }
                continue;
            }
            match (shared(ch), own) {
                (Some(a), Some(b)) if a == b => {}
                (_, Some(b)) => out.push(self.mapped(ch, b)),
                (Some(_), None) if l.geom == Geom::Qq && ch == Channel::X => {
                    out.push(if self.py { "x=None".into() } else { self.after_stat("x", "theoretical") });
                }
                (Some(_), None) if ch == Channel::Y && l.geom.computed_y(&l.params).is_some() => {
                    out.push(self.after_stat("y", l.geom.computed_y(&l.params).unwrap_or("count")));
                }
                // Text columns split the data into groups, even if the geom does not draw them.
                (Some(a), None) if l.geom.uses(ch) || (self.c.is_text(a) && ch != Channel::Label) => {
                    out.push(self.arg(ch.name(), self.name("NULL", "None")));
                }
                _ => {}
            }
        }
        if matches!(l.geom, Geom::Histogram | Geom::Freqpoly) && l.params.bin_y == BinY::Density && shared(Channel::Y).is_none() {
            out.push(self.after_stat("y", "density"));
        }
        out
    }

    fn position(&self, l: &'a Layer) -> Option<String> {
        let p = &l.params;
        let named = |s: &str| Some(self.arg("position", format!("\"{s}\"")));
        let has_width = matches!(
            l.geom,
            Geom::Bar | Geom::Col | Geom::Histogram | Geom::Boxplot | Geom::Violin | Geom::ErrorBar | Geom::Crossbar | Geom::Tile
        );
        match l.position {
            Position::Dodge if p.dodge_width.is_some() || !has_width => {
                let w = p.dodge_width.unwrap_or(0.9 * self.c.resolution(l, Channel::X));
                Some(self.arg("position", format!("position_dodge({})", self.arg("width", num(w)))))
            }
            Position::Jitter if l.geom != Geom::Jitter => {
                Some(self.arg("position", call("position_jitter", &self.jitter(l), self.step())))
            }
            Position::Nudge => {
                let args = [self.arg("x", num(p.nudge_x)), self.arg("y", num(p.nudge_y))];
                Some(self.arg("position", format!("position_nudge({})", args.join(", "))))
            }
            pos if pos == l.geom.default_position() => None,
            pos => named(pos.name()),
        }
    }

    fn jitter(&self, l: &Layer) -> Vec<String> {
        [("width", l.params.jitter_width), ("height", l.params.jitter_height)]
            .into_iter()
            .filter_map(|(k, v)| v.map(|v| self.arg(k, num(v))))
            .collect()
    }

    fn shape(&self, s: Shape) -> String {
        if !self.py {
            return self.str(match s {
                Shape::OpenCircle => "circle open",
                Shape::OpenTriangle => "triangle open",
                Shape::OpenSquare => "square open",
                s => s.name(),
            });
        }
        match s {
            Shape::Circle | Shape::OpenCircle => "\"o\"".into(),
            Shape::Triangle | Shape::OpenTriangle => "\"^\"".into(),
            Shape::Square | Shape::OpenSquare => "\"s\"".into(),
            Shape::Plus => "\"+\"".into(),
            Shape::SquareCross => "\"$⊠$\"".into(),
            Shape::Asterisk => "(8, 2, 0)".into(),
            Shape::Diamond => "\"D\"".into(),
            Shape::Cross => "\"x\"".into(),
        }
    }

    fn linetype(&self, l: Linetype) -> String {
        if !self.py {
            return self.str(l.name());
        }
        match l.pattern() {
            [] => "\"solid\"".into(),
            p => format!("(0, ({}))", p.iter().map(|v| num(*v)).collect::<Vec<_>>().join(", ")),
        }
    }

    fn layer(&mut self, l: &'a Layer) -> String {
        let c = self.c;
        let p = &l.params;
        let look = draw::defaults(l.geom, p, &c.spec.theme);
        let mut args = vec![];
        let aes = self.layer_aes(l);
        if !aes.is_empty() {
            args.push(call("aes", &aes, self.step()));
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

        // Settings of the statistic and the geom.
        match l.geom {
            Geom::HLine => args.push(self.arg("yintercept", num(p.yintercept))),
            Geom::VLine => args.push(self.arg("xintercept", num(p.xintercept))),
            Geom::ABLine => {
                args.push(self.arg("slope", num(p.slope)));
                args.push(self.arg("intercept", num(p.intercept)));
            }
            Geom::Jitter if name == "geom_jitter" => args.extend(self.jitter(l)),
            Geom::Histogram | Geom::Freqpoly => match p.binwidth {
                Some(w) => args.push(self.arg("binwidth", num(w))),
                None => {
                    let width = c.bin_width(l);
                    args.push(match width {
                        Some(w) if c.limited() => self.arg("binwidth", num(w)),
                        _ => self.arg("bins", p.bins),
                    });
                    if !self.py {
                        args.extend(width.map(|w| self.arg("boundary", num(w / 2.0))));
                    }
                }
            },
            Geom::Bin2d => {
                let span = |ch| c.range(ch).filter(|_| c.limited()).map(|(a, b)| (b - a) / p.bins as f64);
                let widths = p.binwidth.map(|w| (w, w)).or_else(|| span(Channel::X).zip(span(Channel::Y)));
                args.push(match widths {
                    Some((x, y)) => self.arg("binwidth", self.limits((Some(x), Some(y)))),
                    None => self.arg("bins", p.bins),
                });
                if self.py && !free(Channel::Fill) {
                    add_note(&mut self.notes, "plotnine always colors 2D bins by the number of rows.");
                }
                if self.py {
                    add_note(&mut self.notes, "plotnine starts 2D bins at another value, so some counts differ.");
                } else if let (Some(x), Some(y)) = (c.range(Channel::X), c.range(Channel::Y)) {
                    args.push(self.arg("boundary", format!("c({}, {})", num(x.0), num(y.0))));
                }
            }
            Geom::Density if p.adjust != 1.0 => args.push(self.arg("adjust", num(p.adjust))),
            Geom::Violin => {
                if p.adjust != 1.0 {
                    args.push(self.arg("adjust", num(p.adjust)));
                }
                if !p.trim {
                    args.push(self.arg("trim", self.bool(false)));
                    if self.py {
                        add_note(&mut self.notes, "plotnine ends the tails of violins at another value.");
                    }
                }
                if p.width.is_some() {
                    args.push(self.arg("width", num(c.width(l))));
                }
            }
            Geom::Smooth => {
                let lm = c.method(l) == SmoothMethod::Lm;
                args.push(self.arg("method", if lm { "\"lm\"" } else { "\"loess\"" }));
                if !self.py {
                    args.push("formula = y ~ x".into());
                }
                if !lm {
                    args.push(self.arg("span", num(p.span)));
                }
                if !p.se {
                    args.push(self.arg("se", self.bool(false)));
                } else if p.level != 0.95 {
                    args.push(self.arg("level", num(p.level)));
                }
            }
            Geom::Boxplot => {
                args.push(self.arg("width", num(c.width(l))));
                if p.coef != 1.5 {
                    args.push(self.arg("coef", num(p.coef)));
                }
                if !p.outliers {
                    args.push(if self.py { "outlier_shape=\"\"".into() } else { "outliers = FALSE".to_owned() });
                }
            }
            Geom::Bar | Geom::Col | Geom::Tile | Geom::Crossbar if p.width.is_some() || (self.py && l.geom == Geom::Crossbar) => args.push(self.arg("width", num(c.width(l)))),
            Geom::ErrorBar => args.push(self.arg("width", num(c.width(l)))),
            Geom::Rug if p.rug_length != 0.03 => args.push(if self.py {
                self.arg("length", num(p.rug_length))
            } else {
                format!("length = unit({}, \"npc\")", num(p.rug_length))
            }),
            Geom::Text | Geom::Label if self.py && c.column(l, Channel::Label).is_some_and(|n| !c.is_text(n)) => {
                args.push("format_string=\"{:g}\"".into());
            }
            _ => {}
        }
        args.extend(self.position(l));

        // Constant looks.
        if free(Channel::Color)
            && let Some(v) = &look.color
        {
            args.push(self.arg("color", self.str(v)));
        }
        if l.geom.uses(Channel::Fill)
            && free(Channel::Fill)
            && l.geom != Geom::Bin2d
            && let Some(v) = &look.fill
        {
            args.push(self.arg("fill", self.str(v)));
        }
        if let Some(a) = p.alpha
            && free(Channel::Alpha)
        {
            args.push(self.arg("alpha", num(a)));
        }
        let points = matches!(l.geom, Geom::Point | Geom::Jitter | Geom::Count | Geom::Qq);
        let words = matches!(l.geom, Geom::Text | Geom::Label);
        if free(Channel::Size) && (points && l.geom != Geom::Count || words) {
            let v = if words { self.text_size(look.size) } else { self.point(look.size) };
            args.push(self.arg("size", size(v)));
        }
        if l.geom == Geom::PointRange {
            if self.py {
                // One size sets the line, and `fatten` how much larger the point is.
                let line = look.linewidth * PT / PY;
                args.push(self.arg("size", size(line)));
                if free(Channel::Size) {
                    args.push(self.arg("fatten", size(self.point(look.size * 4.0) / line)));
                }
            } else {
                if free(Channel::Size) {
                    args.push(self.arg("size", size(look.size)));
                }
                args.push(self.arg("linewidth", self.line(look.linewidth)));
            }
        } else if !points && !words && (look.color.is_some() || !free(Channel::Color)) {
            args.push(self.arg(self.line_name(), self.line(look.linewidth)));
        }
        if let Some(s) = p.shape
            && l.geom.uses(Channel::Shape)
            && free(Channel::Shape)
        {
            args.push(self.arg("shape", self.shape(s)));
            if self.py && matches!(s, Shape::OpenCircle | Shape::OpenTriangle | Shape::OpenSquare) {
                args.push("fill=\"none\"".into());
            }
        }
        if let Some(t) = p.linetype
            && l.geom.uses(Channel::Linetype)
            && free(Channel::Linetype)
        {
            args.push(self.arg("linetype", self.linetype(t)));
        }
        call(name, &args, self.step())
    }

    fn scales(&mut self) -> Vec<String> {
        let c = self.c;
        let mut out = vec![];
        let polar = matches!(c.spec.coord, Coord::Polar { .. });
        for (axis, s, built) in [("x", &c.spec.scales.x, &c.built.x_scales[0]), ("y", &c.spec.scales.y, &c.built.y_scales[0])] {
            let mut args = vec![];
            let discrete = built.is_discrete();
            if !discrete {
                if is_set(s.limits) {
                    let l = if s.transform == Transform::Reverse { (s.limits.1, s.limits.0) } else { s.limits };
                    args.push(self.arg("limits", self.limits(l)));
                }
                if s.n_breaks != 5 {
                    if !self.py {
                        args.push(format!("n.breaks = {}", s.n_breaks));
                    } else {
                        let f = if s.transform == Transform::Log10 { "breaks_log" } else { "breaks_extended" };
                        self.import(f);
                        args.push(format!("breaks={f}(n={})", s.n_breaks));
                    }
                }
                // Large numbers would be written as 1e+05.
                let large = built.breaks.iter().any(|b| s.transform.inverse(*b).abs() >= 1e5 - 1.0);
                if self.py && (large || s.transform == Transform::Log10) {
                    args.push("labels=lambda values: [f\"{v:.10g}\" for v in values]".into());
                } else if large {
                    args.push("labels = scales::label_number(big.mark = \"\")".into());
                }
            }
            if let Some(e) = s.expand
                && !polar
            {
                args.push(match (self.py, discrete) {
                    (false, false) => format!("expand = expansion(mult = {})", num(e)),
                    (false, true) => format!("expand = expansion(add = {})", num(e)),
                    (true, false) => format!("expand=({}, 0)", num(e)),
                    (true, true) => format!("expand=(0, {})", num(e)),
                });
            }
            // The axis on the right of the page is x if the axes are swapped.
            let vertical = if c.spec.coord.is_flipped() { "x" } else { "y" };
            if c.spec.theme.y_axis_right && axis == vertical && !polar {
                if self.py {
                    add_note(&mut self.notes, "plotnine can't put the vertical axis on the right side, so it is on the left.");
                } else {
                    args.push(format!("position = \"{}\"", if axis == "x" { "top" } else { "right" }));
                }
            }
            let kind = match (discrete, s.transform) {
                (true, _) => "discrete",
                (_, Transform::Identity) => "continuous",
                (_, Transform::Log10) => "log10",
                (_, Transform::Sqrt) => "sqrt",
                (_, Transform::Reverse) => "reverse",
            };
            if !args.is_empty() || !matches!(kind, "discrete" | "continuous") {
                out.push(call(&format!("scale_{axis}_{kind}"), &args, self.step()));
            }
        }
        for ch in LEGENDS {
            out.extend(self.scale(ch));
        }
        out
    }

    fn import(&mut self, name: &'static str) {
        if !self.imports.contains(&name) {
            self.imports.push(name);
        }
    }

    /// Whether 2D bins show a count, though the chart fills them by a column.
    fn counts_bins(&self, ch: Channel) -> bool {
        self.py && ch == Channel::Fill && self.c.spec.layers.iter().any(|l| l.geom == Geom::Bin2d && self.c.column(l, ch).is_some())
    }

    fn scale(&self, ch: Channel) -> Option<String> {
        let spec = self.c.spec;
        let name = ch.name();
        let count = AesScale::Continuous { title: "count".into(), domain: (0.0, 1.0) };
        let scale = if self.counts_bins(ch) { &count } else { self.c.built.aes.get(&ch)? };
        let f = |kind: &str, args: &[String]| {
            let mut args = args.to_vec();
            // Without this, the levels are in the order of the layers.
            if self.c.mixed(ch)
                && let AesScale::Discrete { levels, .. } = scale
            {
                args.push(self.arg("limits", self.strings(levels)));
            }
            Some(call(&format!("scale_{name}_{kind}"), &args, self.step()))
        };
        let palette = if ch == Channel::Fill { &spec.scales.fill } else { &spec.scales.color };
        match (ch, scale) {
            (Channel::Color | Channel::Fill, AesScale::Discrete { levels, values, .. }) => match palette {
                Palette::Hue if !self.py && !self.c.mixed(ch) => None,
                Palette::Viridis(o) if self.py => f("cmap_d", &[self.arg("cmap_name", self.str(o))]),
                Palette::Viridis("viridis") => f("viridis_d", &[]),
                Palette::Viridis(o) => f("viridis_d", &[self.arg("option", self.str(o))]),
                Palette::Brewer(b) if BREWER.iter().any(|(n, kind, cols)| n == b && *kind == "qual" && levels.len() <= cols.len()) => {
                    let mut args = vec![self.arg("palette", self.str(b))];
                    if self.py {
                        args.insert(0, "type=\"qual\"".into());
                    }
                    f("brewer", &args)
                }
                _ => f("manual", &[self.arg("values", self.strings(values))]),
            },
            (Channel::Color | Channel::Fill, AesScale::Continuous { .. }) => {
                let gradient = |colors: &[String]| f("gradientn", &[self.arg("colors", self.strings(colors))]);
                match palette {
                    Palette::Hue if !self.py => None,
                    Palette::Hue => f("gradient", &["low=\"#132b43\"".into(), "high=\"#56b1f7\"".into()]),
                    Palette::Viridis(o) if self.py => f("cmap", &[self.arg("cmap_name", self.str(o))]),
                    Palette::Viridis("viridis") => f("viridis_c", &[]),
                    Palette::Viridis(o) => f("viridis_c", &[self.arg("option", self.str(o))]),
                    Palette::Brewer(b) => match BREWER.iter().find(|(n, _, _)| n == b) {
                        Some((_, "qual", cols)) => gradient(&cols.iter().map(|s| s.to_string()).collect::<Vec<_>>()),
                        _ => f("distiller", &[self.arg("palette", self.str(b)), self.arg("direction", 1)]),
                    },
                    Palette::Gradient { low, high } => f("gradient", &[self.arg("low", self.str(low)), self.arg("high", self.str(high))]),
                    Palette::Gradient2 { low, mid, high, midpoint } => f(
                        "gradient2",
                        &[
                            self.arg("low", self.str(low)),
                            self.arg("mid", self.str(mid)),
                            self.arg("high", self.str(high)),
                            self.arg("midpoint", num(*midpoint)),
                        ],
                    ),
                    Palette::Manual(v) if !v.is_empty() => gradient(v),
                    Palette::Theme | Palette::Manual(_) => gradient(&spec.theme.gradient),
                }
            }
            (Channel::Size, _) => {
                let (a, b) = spec.scales.size_range;
                if !self.py && (a, b) == (1.0, 6.0) {
                    return None;
                }
                let words = self.c.spec.layers.iter().filter(|l| self.c.column(l, ch).is_some()).all(|l| matches!(l.geom, Geom::Text | Geom::Label));
                let words = words && !self.c.spec.layers.iter().any(|l| l.geom == Geom::Count);
                let s = |v: f64| size(if words { self.text_size(v) } else { self.point(v) });
                let range = if self.py { format!("({}, {})", s(a), s(b)) } else { format!("c({}, {})", s(a), s(b)) };
                Some(format!("scale_size({})", self.arg("range", range)))
            }
            (Channel::Alpha, _) => {
                let (a, b) = spec.scales.alpha_range;
                let range = if self.py { format!("({}, {})", num(a), num(b)) } else { format!("c({}, {})", num(a), num(b)) };
                ((a, b) != (0.1, 1.0)).then(|| format!("scale_alpha({})", self.arg("range", range)))
            }
            (Channel::Shape, AesScale::Discrete { values, .. }) if self.py || self.c.mixed(ch) || values.len() > Shape::PALETTE.len() => {
                let v: Vec<String> = values.iter().filter_map(|s| draw::shape_by_name(s)).map(|s| self.shape(s)).collect();
                f("manual", &[self.arg("values", self.list(&v))])
            }
            (Channel::Linetype, AesScale::Discrete { values, .. }) => {
                let v: Vec<String> = values.iter().filter_map(|s| draw::linetype_by_name(s)).map(|s| self.linetype(s)).collect();
                f("manual", &[self.arg("values", self.list(&v))])
            }
            _ => None,
        }
    }

    fn coord(&mut self) -> Option<String> {
        let mut args = vec![];
        let (xlim, ylim) = self.c.zoom();
        for (k, l) in [("xlim", xlim), ("ylim", ylim)] {
            if is_set(l) {
                args.push(self.arg(k, self.limits(l)));
            }
        }
        match self.c.spec.coord {
            Coord::Polar { .. } if self.py => {
                add_note(&mut self.notes, "plotnine has no polar coordinates, so this chart is drawn with straight axes.");
                None
            }
            Coord::Polar { theta: Theta::X } => Some("coord_polar()".into()),
            Coord::Polar { theta: Theta::Y } => Some("coord_polar(theta = \"y\")".into()),
            Coord::Cartesian { flip: true, ratio, .. } => {
                if ratio.is_some() {
                    let library = self.language().library();
                    add_note(&mut self.notes, format!("{library} can't fix the aspect ratio of swapped axes, so the ratio is left out."));
                }
                Some(call("coord_flip", &args, self.step()))
            }
            Coord::Cartesian { ratio: Some(r), .. } => {
                args.insert(0, self.arg("ratio", num(r)));
                Some(call("coord_fixed", &args, self.step()))
            }
            _ if args.is_empty() => None,
            _ => Some(call("coord_cartesian", &args, self.step())),
        }
    }

    fn facet(&self) -> Option<String> {
        let scales = |s: &FacetScales| {
            (*s != FacetScales::Fixed).then(|| self.arg("scales", self.str(&s.name().replace(' ', "_"))))
        };
        let var = |c: &str| if self.py { self.str(c) } else { format!("vars({})", Self::symbol(c)) };
        match &self.c.spec.facet {
            Facet::None => None,
            Facet::Wrap { column, scales: s, .. } => {
                let mut args = vec![var(column), self.arg("ncol", self.c.built.ncol)];
                args.extend(scales(s));
                Some(call("facet_wrap", &args, self.step()))
            }
            Facet::Grid { rows: None, cols: None, .. } => None,
            Facet::Grid { rows, cols, scales: s } => {
                let mut args: Vec<String> = vec![];
                args.extend(rows.as_ref().map(|r| self.arg("rows", var(r))));
                args.extend(cols.as_ref().map(|r| self.arg("cols", var(r))));
                args.extend(scales(s));
                Some(call("facet_grid", &args, self.step()))
            }
        }
    }

    fn labels(&self) -> String {
        let l = &self.c.spec.labels;
        let mut args = vec![];
        for (k, v) in [("title", &l.title), ("subtitle", &l.subtitle)] {
            if !v.is_empty() {
                args.push(self.arg(k, self.str(v)));
            }
        }
        args.push(self.arg("x", self.str(&self.c.built.x_title)));
        args.push(self.arg("y", self.str(&self.c.built.y_title)));
        for ch in LEGENDS {
            if self.counts_bins(ch) {
                args.push(self.arg("fill", "\"count\""));
            } else if let Some(t) = self.c.legend_title(ch) {
                args.push(self.arg(ch.name(), self.str(t)));
            }
        }
        if !l.caption.is_empty() {
            args.push(self.arg("caption", self.str(&l.caption)));
        }
        call("labs", &args, self.step())
    }

    fn theme(&self) -> String {
        let t = &self.c.spec.theme;
        let fs = t.font_size;
        // ggplot2 separates the words of an element with dots, and plotnine with underscores.
        let set = |k: &str, v: String| self.arg(&if self.py { k.replace('.', "_") } else { k.to_owned() }, v);
        let blank = || "element_blank()".to_owned();
        let text = |s: f64, color: &str, more: &[String]| {
            let mut a = vec![self.arg("size", size(s)), self.arg("color", self.str(color))];
            a.extend_from_slice(more);
            call("element_text", &a, self.step())
        };
        // Theme lines are measured in points in plotnine.
        let line = |color: &str, px: f64| {
            let w = if self.py { size(px) } else { size(px / PT * R_LINE) };
            format!("element_line({}, {})", self.arg("color", self.str(color)), self.arg(self.line_name(), w))
        };
        let none = if self.py { "\"none\"" } else { "NA" };
        let rect = |fill: &str| format!("element_rect({}, {})", self.arg("fill", self.str(fill)), self.arg("color", none));
        let face = |bold: bool| {
            let v = if bold { "\"bold\"" } else if self.py { "\"normal\"" } else { "\"plain\"" };
            self.arg(self.name("face", "weight"), v)
        };

        let mut a = vec![set("plot.background", rect(&t.background)), set("panel.background", rect(&t.panel_background))];
        if let Some(b) = &t.panel_border {
            let args = [
                self.arg("fill", none),
                self.arg("color", self.str(b)),
                self.arg(self.line_name(), if self.py { "1".into() } else { size(R_LINE / PT) }),
            ];
            a.push(set("panel.border", call("element_rect", &args, self.step())));
        }
        match &t.grid {
            Some(g) if t.grid_x || t.grid_y => {
                a.push(set("panel.grid.major", line(g, 1.0)));
                if !t.grid_x {
                    a.push(set("panel.grid.major.x", blank()));
                }
                if !t.grid_y {
                    a.push(set("panel.grid.major.y", blank()));
                }
                a.push(set("panel.grid.minor", blank()));
            }
            _ => a.push(set("panel.grid", blank())),
        }
        if let Some(c) = &t.axis_line {
            a.push(set("axis.line", line(c, t.axis_line_width)));
            if !t.y_axis_line {
                a.push(set("axis.line.y", blank()));
            }
            if t.ticks {
                a.push(set("axis.ticks", line(c, 1.0)));
                if self.py {
                    a.push(set("axis.ticks.minor", blank()));
                }
                a.push(set("axis.ticks.length", if self.py { "4".into() } else { "unit(4, \"pt\")".into() }));
            }
        }
        a.push(set("axis.title", text(fs * 1.05, &t.text, &[])));
        a.push(set("axis.text", text(fs, &t.subtle_text, &[])));
        let labels = &self.c.spec.labels;
        if !labels.title.is_empty() {
            let mut more = vec![face(t.title_bold)];
            if self.py {
                more.push("ha=\"left\"".into());
            }
            a.push(set("plot.title", text(fs * t.title_scale, &t.text, &more)));
        }
        let left: &[String] = if self.py { &["ha=\"left\"".into()] } else { &[] };
        if !labels.subtitle.is_empty() {
            a.push(set("plot.subtitle", text(fs * 1.05, &t.subtle_text, left)));
        }
        if !labels.caption.is_empty() {
            a.push(set("plot.caption", text(fs * 0.85, &t.subtle_text, &[])));
        }
        if self.c.spec.facet != Facet::None {
            a.push(set("strip.text", text(fs * 0.9, &t.text, &[])));
            a.push(set("strip.background", rect(strip_color(t))));
        }
        if !self.c.built.aes.is_empty() {
            a.push(set("legend.title", text(fs, &t.text, &[face(false)])));
            a.push(set("legend.text", text(fs * 0.9, &t.subtle_text, &[])));
            if t.legend != LegendPosition::Right {
                a.push(set("legend.position", self.str(t.legend.name())));
            }
            if t.legend == LegendPosition::Top {
                a.push(set("legend.justification.top", "\"left\"".into()));
            }
        }
        if self.py {
            a.push(format!("figure_size=({}, {})", self.inches(self.c.spec.width), self.inches(self.c.spec.height)));
        }
        call("theme", &a, self.step())
    }

    fn inches(&self, px: f64) -> String {
        size(px / 72.0)
    }

    fn read(&self) -> String {
        let used = self.c.used();
        let path = self.str(self.c.csv);
        let texts: Vec<(usize, &Column, &Vec<String>)> = used
            .iter()
            .filter_map(|(i, c)| match &c.data {
                ColumnData::Text(v) => Some((*i, *c, v)),
                _ => None,
            })
            .collect();
        let empty: Vec<&&Column> = texts.iter().filter(|(_, _, v)| v.iter().any(String::is_empty)).map(|(_, c, _)| c).collect();
        // Words that the reader would take for missing values.
        let words: &[&str] = if self.py {
            &["#N/A", "#N/A N/A", "#NA", "-1.#IND", "-1.#QNAN", "-NaN", "-nan", "1.#IND", "1.#QNAN", "<NA>", "N/A", "NA", "NULL", "NaN", "None", "n/a", "nan", "null"]
        } else {
            &["NA"]
        };
        let missing = texts.iter().any(|(_, _, v)| v.iter().any(|s| words.contains(&s.as_str())));
        // A column without a header gets its name after reading.
        let renamed = |i: usize, c: &Column| c.name == format!("column {}", i + 1);

        let mut out = String::new();
        if self.py {
            let mut args = vec![path];
            let types: Vec<String> = texts.iter().filter(|(i, c, _)| !renamed(*i, c)).map(|(_, c, _)| format!("{}: \"str\"", self.str(&c.name))).collect();
            if !types.is_empty() {
                args.push(format!("dtype={{{}}}", types.join(", ")));
            }
            args.push("skipinitialspace=True".into());
            if missing {
                args.push("keep_default_na=False".into());
                args.push("na_values=[\"\"]".into());
            }
            out += &format!("data = {}\n", call("pd.read_csv", &args, 4));
            for (i, c) in &used {
                if renamed(*i, c) {
                    out += &format!("data = data.rename(columns={{data.columns[{i}]: {}}})\n", self.str(&c.name));
                }
            }
            for c in empty {
                let n = self.str(&c.name);
                out += &format!("data[{n}] = data[{n}].fillna(\"NA\")\n");
            }
            return out;
        }
        let types: Vec<String> = used
            .iter()
            .filter(|(i, c)| !renamed(*i, c))
            .map(|(_, c)| format!("{} = {}", Self::symbol(&c.name), if c.is_numeric() { "\"d\"" } else { "\"c\"" }))
            .collect();
        let mut args = vec![path];
        if missing {
            args.push("na = \"\"".into());
        }
        args.push(format!("col_types = {}", if types.is_empty() { "readr::cols()".into() } else { call("readr::cols", &types, 2) }));
        out += &format!("data <- {}\n", call("readr::read_csv", &args, 2));
        for (i, c) in &used {
            if renamed(*i, c) {
                out += &format!("names(data)[{}] <- {}\n", i + 1, self.str(&c.name));
            }
        }
        for c in empty {
            let n = Self::symbol(&c.name);
            out += &format!("data${n}[is.na(data${n})] <- \"NA\"\n");
        }
        let mut sorted = false;
        for (_, c, v) in &texts {
            if locale_order_differs(v) {
                if !sorted {
                    out += "# keep the order of the chart, which sorts capital letters first\n";
                    sorted = true;
                }
                let n = Self::symbol(&c.name);
                out += &format!("data${n} <- factor(data${n}, levels = sort(unique(data${n}), method = \"radix\"))\n");
            }
        }
        out
    }

    fn finish(self, parts: &[String]) -> Code {
        let mut text = String::new();
        if !self.notes.is_empty() {
            text += &format!("# Differences from the original chart:\n{}\n", comments(&self.notes));
        }
        let (w, h) = (self.inches(self.c.spec.width), self.inches(self.c.spec.height));
        if self.py {
            text += "import pandas as pd\nfrom plotnine import *\n";
            if !self.imports.is_empty() {
                text += &format!("from mizani.breaks import {}\n", self.imports.join(", "));
            }
            text += &format!("\n# Change the path if you share this script\n{}\n", self.read());
            text += &format!("chart = (\n{}\n)\n\n", indent(&parts.join("\n+ "), 4));
            text += "chart.show()\n# chart.save(\"chart.png\", dpi=300)\n";
        } else {
            text += &format!("library(ggplot2)\n\n# Change the path if you share this script\n{}\n", self.read());
            let mut it = parts.iter();
            text += &format!("chart <- {} +\n", it.next().map_or("", |s| s));
            text += &indent(&it.cloned().collect::<Vec<_>>().join(" +\n"), 2);
            text += &format!("\n\nchart\n# ggsave(\"chart.png\", chart, width = {w}, height = {h}, dpi = 300)\n");
        }
        Code { text, notes: self.notes }
    }
}

fn call_list(items: &[String]) -> String {
    let s = call("", items, 4);
    format!("[{}]", &s[1..s.len() - 1])
}

/// Whether R could sort these values in another order than the app, which compares characters by
/// their code. R's order depends on the language of the computer.
fn locale_order_differs(values: &[String]) -> bool {
    let mut v: Vec<&String> = values.iter().collect();
    v.sort();
    v.dedup();
    let key = |s: &str| {
        let letters: String = s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect();
        letters
    };
    v.windows(2).any(|w| key(w[0]) >= key(w[1])) || v.iter().any(|s| !s.is_ascii())
}
