//! The plot description: a ggplot-style grammar of layers, mappings, scales, coords and facets.

use crate::Theme;

/// A visual channel that a column can be mapped to (an "aesthetic").
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Channel {
    X,
    Y,
    Xmin,
    Xmax,
    Ymin,
    Ymax,
    Xend,
    Yend,
    Color,
    Fill,
    Alpha,
    Size,
    Shape,
    Linetype,
    Label,
    Group,
    Weight,
}

/// What kind of column a channel takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// x/y: numeric (continuous scale) or text (discrete scale).
    Position,
    /// xmin, yend, …: numeric only.
    NumericPosition,
    /// color/fill/group/label: anything.
    Any,
    Numeric,
    /// shape/linetype.
    Discrete,
}

impl Channel {
    pub const COUNT: usize = 17;
    pub const ALL: [Channel; Self::COUNT] = [
        Channel::X,
        Channel::Y,
        Channel::Xmin,
        Channel::Xmax,
        Channel::Ymin,
        Channel::Ymax,
        Channel::Xend,
        Channel::Yend,
        Channel::Color,
        Channel::Fill,
        Channel::Alpha,
        Channel::Size,
        Channel::Shape,
        Channel::Linetype,
        Channel::Label,
        Channel::Group,
        Channel::Weight,
    ];
    /// Non-positional channels, offered as drop boxes over the plot.
    pub const AESTHETICS: [Channel; 9] = [
        Channel::Color,
        Channel::Fill,
        Channel::Alpha,
        Channel::Size,
        Channel::Shape,
        Channel::Linetype,
        Channel::Label,
        Channel::Group,
        Channel::Weight,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Channel::X => "x",
            Channel::Y => "y",
            Channel::Xmin => "xmin",
            Channel::Xmax => "xmax",
            Channel::Ymin => "ymin",
            Channel::Ymax => "ymax",
            Channel::Xend => "xend",
            Channel::Yend => "yend",
            Channel::Color => "color",
            Channel::Fill => "fill",
            Channel::Alpha => "alpha",
            Channel::Size => "size",
            Channel::Shape => "shape",
            Channel::Linetype => "linetype",
            Channel::Label => "label",
            Channel::Group => "group",
            Channel::Weight => "weight",
        }
    }

    pub fn kind(self) -> Kind {
        use Channel::*;
        match self {
            X | Y => Kind::Position,
            Xmin | Xmax | Ymin | Ymax | Xend | Yend => Kind::NumericPosition,
            Color | Fill | Label | Group => Kind::Any,
            Alpha | Size | Weight => Kind::Numeric,
            Shape | Linetype => Kind::Discrete,
        }
    }

    /// Whether a numeric (or text) column can go on this channel at all.
    pub fn accepts(self, numeric: bool) -> bool {
        match self.kind() {
            Kind::Position | Kind::Any => true,
            Kind::NumericPosition | Kind::Numeric => numeric,
            Kind::Discrete => !numeric,
        }
    }

    /// Position channels measured along x (they share the x scale).
    pub fn is_x(self) -> bool {
        matches!(self, Channel::X | Channel::Xmin | Channel::Xmax | Channel::Xend)
    }

    pub fn is_y(self) -> bool {
        matches!(self, Channel::Y | Channel::Ymin | Channel::Ymax | Channel::Yend)
    }
}

/// Plot-level mapping: which column feeds each channel. Inherited by every layer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aes {
    cols: [Option<String>; Channel::COUNT],
}

impl Aes {
    pub fn get(&self, channel: Channel) -> Option<&str> {
        self.cols[channel as usize].as_deref()
    }

    pub fn get_mut(&mut self, channel: Channel) -> &mut Option<String> {
        &mut self.cols[channel as usize]
    }

    pub fn set(&mut self, channel: Channel, column: impl Into<String>) -> &mut Self {
        self.cols[channel as usize] = Some(column.into());
        self
    }

    /// Builder: `Aes::new().with(Channel::X, "a")`.
    pub fn with(mut self, channel: Channel, column: impl Into<String>) -> Self {
        self.set(channel, column);
        self
    }

    pub fn new() -> Self {
        Self::default()
    }

    pub fn mapped(&self) -> impl Iterator<Item = (Channel, &str)> {
        Channel::ALL.into_iter().filter_map(|c| self.get(c).map(|v| (c, v)))
    }
}

/// A layer's own mapping for a channel, relative to the plot-level one.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum LayerMapping {
    /// Use the plot-level mapping.
    #[default]
    Inherit,
    /// Do not map this channel in this layer.
    Unmapped,
    Column(String),
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct LayerAes {
    cols: [LayerMapping; Channel::COUNT],
}

impl LayerAes {
    pub fn get(&self, channel: Channel) -> &LayerMapping {
        &self.cols[channel as usize]
    }

    pub fn get_mut(&mut self, channel: Channel) -> &mut LayerMapping {
        &mut self.cols[channel as usize]
    }

    /// The column this layer uses for `channel`, given the plot-level mapping.
    pub fn resolve<'a>(&'a self, plot: &'a Aes, channel: Channel) -> Option<&'a str> {
        match self.get(channel) {
            LayerMapping::Inherit => plot.get(channel),
            LayerMapping::Unmapped => None,
            LayerMapping::Column(c) => Some(c),
        }
    }
}

/// Statistical transformation applied to a layer's data before drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    Identity,
    Bin,
    Count,
    Density,
    Boxplot,
    YDensity,
    Smooth,
    Sum,
    Bin2d,
    Summary,
    Ecdf,
    Qq,
    /// Interpolate groups onto shared x values (for stacked areas).
    Align,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Position {
    #[default]
    Identity,
    Stack,
    /// Stack and normalise each x to sum to 1.
    Fill,
    Dodge,
    Jitter,
    Nudge,
}

impl Position {
    pub const ALL: [Position; 6] =
        [Position::Identity, Position::Stack, Position::Fill, Position::Dodge, Position::Jitter, Position::Nudge];

    pub fn name(self) -> &'static str {
        match self {
            Position::Identity => "identity",
            Position::Stack => "stack",
            Position::Fill => "fill",
            Position::Dodge => "dodge",
            Position::Jitter => "jitter",
            Position::Nudge => "nudge",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmoothMethod {
    /// Linear regression.
    Lm,
    /// Local quadratic regression (R's loess, span 0.75 by default).
    Loess,
}

/// What a binning stat puts on y.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinY {
    Count,
    Density,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Shape {
    Circle,
    Triangle,
    Square,
    Plus,
    SquareCross,
    Asterisk,
    Diamond,
    OpenCircle,
    OpenTriangle,
    OpenSquare,
    Cross,
}

impl Shape {
    /// ggplot's default discrete shape palette order.
    pub const PALETTE: [Shape; 6] =
        [Shape::Circle, Shape::Triangle, Shape::Square, Shape::Plus, Shape::SquareCross, Shape::Asterisk];
    pub const ALL: [Shape; 11] = [
        Shape::Circle,
        Shape::Triangle,
        Shape::Square,
        Shape::Plus,
        Shape::SquareCross,
        Shape::Asterisk,
        Shape::Diamond,
        Shape::OpenCircle,
        Shape::OpenTriangle,
        Shape::OpenSquare,
        Shape::Cross,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Shape::Circle => "circle",
            Shape::Triangle => "triangle",
            Shape::Square => "square",
            Shape::Plus => "plus",
            Shape::SquareCross => "square cross",
            Shape::Asterisk => "asterisk",
            Shape::Diamond => "diamond",
            Shape::OpenCircle => "open circle",
            Shape::OpenTriangle => "open triangle",
            Shape::OpenSquare => "open square",
            Shape::Cross => "cross",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Linetype {
    Solid,
    Dashed,
    Dotted,
    DotDash,
    LongDash,
    TwoDash,
}

impl Linetype {
    /// ggplot's default discrete linetype palette order ("solid", "22", "42", "44", "13", "1343").
    pub const PALETTE: [Linetype; 6] =
        [Linetype::Solid, Linetype::Dashed, Linetype::LongDash, Linetype::TwoDash, Linetype::Dotted, Linetype::DotDash];

    pub fn name(self) -> &'static str {
        match self {
            Linetype::Solid => "solid",
            Linetype::Dashed => "dashed",
            Linetype::Dotted => "dotted",
            Linetype::DotDash => "dotdash",
            Linetype::LongDash => "longdash",
            Linetype::TwoDash => "twodash",
        }
    }

    /// Dash pattern in multiples of the line width (R's hex-digit notation).
    pub fn pattern(self) -> &'static [f64] {
        match self {
            Linetype::Solid => &[],
            Linetype::Dashed => &[4.0, 4.0],
            Linetype::Dotted => &[1.0, 3.0],
            Linetype::DotDash => &[1.0, 3.0, 4.0, 3.0],
            Linetype::LongDash => &[7.0, 3.0],
            Linetype::TwoDash => &[2.0, 2.0, 6.0, 2.0],
        }
    }
}

/// Per-layer settings: constant aesthetics and geom/stat parameters. `None` means the geom's default.
#[derive(Debug, Clone, PartialEq)]
pub struct Params {
    pub color: Option<String>,
    pub fill: Option<String>,
    pub alpha: Option<f64>,
    /// Point size, ggplot units (≈ mm; default 1.5).
    pub size: Option<f64>,
    /// Line width, ggplot units (mm; default 0.5).
    pub linewidth: Option<f64>,
    pub shape: Option<Shape>,
    pub linetype: Option<Linetype>,

    // stat_bin / stat_bin2d
    pub bins: usize,
    pub binwidth: Option<f64>,
    pub bin_y: BinY,
    // stat_density / stat_ydensity
    pub adjust: f64,
    /// Violin: trim the density to the data range.
    pub trim: bool,
    // stat_smooth
    pub method: Option<SmoothMethod>,
    pub span: f64,
    pub se: bool,
    pub level: f64,
    // geom_boxplot
    pub coef: f64,
    pub outliers: bool,
    /// Bar/box/tile width as a fraction of the data resolution (default 0.9).
    pub width: Option<f64>,
    // reference lines
    pub xintercept: f64,
    pub yintercept: f64,
    pub slope: f64,
    pub intercept: f64,
    // positions
    pub jitter_width: Option<f64>,
    pub jitter_height: Option<f64>,
    pub nudge_x: f64,
    pub nudge_y: f64,
    pub dodge_width: Option<f64>,
    // text
    pub text_size: f64,
    // rug
    pub rug_length: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self {
            color: None,
            fill: None,
            alpha: None,
            size: None,
            linewidth: None,
            shape: None,
            linetype: None,
            bins: 30,
            binwidth: None,
            bin_y: BinY::Count,
            adjust: 1.0,
            trim: true,
            method: None,
            span: 0.75,
            se: true,
            level: 0.95,
            coef: 1.5,
            outliers: true,
            width: None,
            xintercept: 0.0,
            yintercept: 0.0,
            slope: 1.0,
            intercept: 0.0,
            jitter_width: None,
            jitter_height: None,
            nudge_x: 0.0,
            nudge_y: 0.0,
            dodge_width: None,
            text_size: 3.88,
            rug_length: 0.03,
        }
    }
}

/// The geometric object a layer draws (ggplot's `geom_*`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Geom {
    #[default]
    Point,
    Jitter,
    Count,
    Line,
    Path,
    Step,
    Area,
    Ribbon,
    Bar,
    Col,
    Histogram,
    Freqpoly,
    Density,
    Boxplot,
    Violin,
    Smooth,
    Text,
    Label,
    Tile,
    Rect,
    Bin2d,
    Segment,
    HLine,
    VLine,
    ABLine,
    ErrorBar,
    LineRange,
    PointRange,
    Crossbar,
    Rug,
    Qq,
    Ecdf,
}

impl Geom {
    pub const ALL: [Geom; 32] = [
        Geom::Point,
        Geom::Jitter,
        Geom::Count,
        Geom::Line,
        Geom::Path,
        Geom::Step,
        Geom::Area,
        Geom::Ribbon,
        Geom::Bar,
        Geom::Col,
        Geom::Histogram,
        Geom::Freqpoly,
        Geom::Density,
        Geom::Boxplot,
        Geom::Violin,
        Geom::Smooth,
        Geom::Text,
        Geom::Label,
        Geom::Tile,
        Geom::Rect,
        Geom::Bin2d,
        Geom::Segment,
        Geom::HLine,
        Geom::VLine,
        Geom::ABLine,
        Geom::ErrorBar,
        Geom::LineRange,
        Geom::PointRange,
        Geom::Crossbar,
        Geom::Rug,
        Geom::Qq,
        Geom::Ecdf,
    ];

    /// Menu groups for choosing a geom.
    pub const GROUPS: [(&'static str, &'static [Geom]); 7] = [
        ("Points", &[Geom::Point, Geom::Jitter, Geom::Count, Geom::Rug]),
        ("Lines", &[Geom::Line, Geom::Path, Geom::Step, Geom::Smooth, Geom::Segment]),
        ("Areas & bars", &[Geom::Area, Geom::Ribbon, Geom::Bar, Geom::Col, Geom::Tile, Geom::Rect]),
        ("Distributions", &[Geom::Histogram, Geom::Freqpoly, Geom::Density, Geom::Boxplot, Geom::Violin, Geom::Ecdf, Geom::Qq, Geom::Bin2d]),
        ("Intervals", &[Geom::ErrorBar, Geom::LineRange, Geom::PointRange, Geom::Crossbar]),
        ("Text", &[Geom::Text, Geom::Label]),
        ("Reference lines", &[Geom::HLine, Geom::VLine, Geom::ABLine]),
    ];

    pub fn name(self) -> &'static str {
        match self {
            Geom::Point => "Point",
            Geom::Jitter => "Jitter",
            Geom::Count => "Count",
            Geom::Line => "Line",
            Geom::Path => "Path",
            Geom::Step => "Step",
            Geom::Area => "Area",
            Geom::Ribbon => "Ribbon",
            Geom::Bar => "Bar",
            Geom::Col => "Column",
            Geom::Histogram => "Histogram",
            Geom::Freqpoly => "Frequency polygon",
            Geom::Density => "Density",
            Geom::Boxplot => "Boxplot",
            Geom::Violin => "Violin",
            Geom::Smooth => "Smooth",
            Geom::Text => "Text",
            Geom::Label => "Label",
            Geom::Tile => "Tile",
            Geom::Rect => "Rectangle",
            Geom::Bin2d => "2D bins",
            Geom::Segment => "Segment",
            Geom::HLine => "Horizontal line",
            Geom::VLine => "Vertical line",
            Geom::ABLine => "Reference line (a + bx)",
            Geom::ErrorBar => "Error bar",
            Geom::LineRange => "Line range",
            Geom::PointRange => "Point range",
            Geom::Crossbar => "Crossbar",
            Geom::Rug => "Rug",
            Geom::Qq => "Q–Q",
            Geom::Ecdf => "ECDF",
        }
    }

    pub fn stat(self) -> Stat {
        match self {
            Geom::Histogram | Geom::Freqpoly => Stat::Bin,
            Geom::Bar => Stat::Count,
            Geom::Density => Stat::Density,
            Geom::Boxplot => Stat::Boxplot,
            Geom::Violin => Stat::YDensity,
            Geom::Smooth => Stat::Smooth,
            Geom::Count => Stat::Sum,
            Geom::Bin2d => Stat::Bin2d,
            Geom::Ecdf => Stat::Ecdf,
            Geom::Qq => Stat::Qq,
            Geom::Area => Stat::Align,
            _ => Stat::Identity,
        }
    }

    pub fn default_position(self) -> Position {
        match self {
            Geom::Bar | Geom::Col | Geom::Histogram | Geom::Area => Position::Stack,
            Geom::Boxplot | Geom::Violin => Position::Dodge,
            Geom::Jitter => Position::Jitter,
            _ => Position::Identity,
        }
    }

    /// Channels that must be mapped before the layer can be drawn.
    pub fn required(self) -> &'static [Channel] {
        use Channel::*;
        match self {
            Geom::Point | Geom::Jitter | Geom::Count | Geom::Line | Geom::Path | Geom::Step | Geom::Area | Geom::Col => &[X, Y],
            Geom::Tile | Geom::Smooth | Geom::Bin2d => &[X, Y],
            Geom::Text | Geom::Label => &[X, Y, Label],
            Geom::Bar | Geom::Histogram | Geom::Freqpoly | Geom::Density | Geom::Ecdf | Geom::Rug => &[X],
            Geom::Boxplot | Geom::Violin | Geom::Qq => &[Y],
            Geom::Ribbon | Geom::ErrorBar | Geom::LineRange => &[X, Ymin, Ymax],
            Geom::PointRange | Geom::Crossbar => &[X, Y, Ymin, Ymax],
            Geom::Rect => &[Xmin, Xmax, Ymin, Ymax],
            Geom::Segment => &[X, Y, Xend, Yend],
            Geom::HLine | Geom::VLine | Geom::ABLine => &[],
        }
    }

    /// Whether this geom reads a column mapped to `channel`. Unused mappings are ignored.
    pub fn uses(self, channel: Channel) -> bool {
        use Channel::*;
        if self.required().contains(&channel) || channel == Group {
            return true;
        }
        let lines = matches!(
            self,
            Geom::Line | Geom::Path | Geom::Step | Geom::Smooth | Geom::Segment | Geom::Freqpoly | Geom::Ecdf | Geom::HLine | Geom::VLine | Geom::ABLine
        );
        let filled = matches!(
            self,
            Geom::Area | Geom::Ribbon | Geom::Bar | Geom::Col | Geom::Histogram | Geom::Density | Geom::Boxplot | Geom::Violin | Geom::Tile | Geom::Rect | Geom::Bin2d | Geom::Crossbar | Geom::Label | Geom::Smooth
        );
        let points = matches!(self, Geom::Point | Geom::Jitter | Geom::Count | Geom::PointRange | Geom::Qq);
        match channel {
            X => matches!(self, Geom::Boxplot | Geom::Violin | Geom::Rug),
            Y => matches!(self, Geom::Rug),
            Color | Alpha => true,
            Fill => filled,
            Size => points || matches!(self, Geom::Text | Geom::Label),
            Shape => points,
            Linetype => lines || filled,
            Label => false,
            Weight => matches!(self, Geom::Bar | Geom::Histogram | Geom::Freqpoly | Geom::Density | Geom::Boxplot | Geom::Violin | Geom::Smooth | Geom::Bin2d),
            _ => false,
        }
    }

    /// Whether a numeric (or text) column can be mapped to `channel` for this geom.
    pub fn accepts(self, channel: Channel, numeric: bool) -> bool {
        if !self.uses(channel) || !channel.accepts(numeric) {
            return false;
        }
        // These stats need a continuous variable.
        let continuous_x = matches!(self, Geom::Histogram | Geom::Freqpoly | Geom::Density | Geom::Ecdf | Geom::Smooth | Geom::Bin2d);
        let continuous_y = matches!(self, Geom::Boxplot | Geom::Violin | Geom::Qq | Geom::Smooth | Geom::Bin2d);
        match channel {
            Channel::X if continuous_x => numeric,
            Channel::Y if continuous_y => numeric,
            _ => true,
        }
    }

    /// Default label for an axis whose values the stat computes.
    pub fn computed_y(self, params: &Params) -> Option<&'static str> {
        match self {
            Geom::Histogram | Geom::Freqpoly => Some(match params.bin_y {
                BinY::Count => "count",
                BinY::Density => "density",
            }),
            Geom::Bar => Some("count"),
            Geom::Density => Some("density"),
            Geom::Ecdf => Some("ecdf"),
            _ => None,
        }
    }

    pub fn computed_x(self) -> Option<&'static str> {
        match self {
            Geom::Qq => Some("theoretical"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub geom: Geom,
    pub aes: LayerAes,
    pub params: Params,
    pub position: Position,
}

impl Layer {
    pub fn new(geom: Geom) -> Self {
        Self { geom, aes: LayerAes::default(), params: Params::default(), position: geom.default_position() }
    }

    pub fn stat(&self) -> Stat {
        self.geom.stat()
    }

    /// The column for `channel` in this layer, if the geom uses it.
    pub fn column<'a>(&'a self, plot: &'a Aes, channel: Channel) -> Option<&'a str> {
        if self.geom.uses(channel) { self.aes.resolve(plot, channel) } else { None }
    }

    /// Required channels with no column.
    pub fn missing<'a>(&'a self, plot: &'a Aes) -> impl Iterator<Item = Channel> + 'a {
        self.geom.required().iter().copied().filter(move |&c| self.aes.resolve(plot, c).is_none())
    }
}

/// Transformation of a continuous position scale.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Transform {
    #[default]
    Identity,
    Log10,
    Sqrt,
    Reverse,
}

impl Transform {
    pub const ALL: [Transform; 4] = [Transform::Identity, Transform::Log10, Transform::Sqrt, Transform::Reverse];

    pub fn name(self) -> &'static str {
        match self {
            Transform::Identity => "linear",
            Transform::Log10 => "log10",
            Transform::Sqrt => "sqrt",
            Transform::Reverse => "reverse",
        }
    }

    pub fn apply(self, v: f64) -> f64 {
        match self {
            Transform::Identity => v,
            Transform::Log10 => {
                if v > 0.0 {
                    v.log10()
                } else {
                    f64::NAN
                }
            }
            Transform::Sqrt => {
                if v >= 0.0 {
                    v.sqrt()
                } else {
                    f64::NAN
                }
            }
            Transform::Reverse => -v,
        }
    }

    pub fn inverse(self, v: f64) -> f64 {
        match self {
            Transform::Identity => v,
            Transform::Log10 => 10f64.powf(v),
            Transform::Sqrt => v * v,
            Transform::Reverse => -v,
        }
    }
}

/// Options for the x or y scale.
#[derive(Debug, Clone, PartialEq)]
pub struct PositionScale {
    pub transform: Transform,
    /// Data limits (in data units). Values outside are dropped, as in ggplot's `limits`.
    pub limits: (Option<f64>, Option<f64>),
    /// Approximate number of breaks.
    pub n_breaks: usize,
    /// Expansion added on each side: a fraction of the range for a continuous scale, or units
    /// (levels) for a discrete one. `None` = ggplot's default (5% / 0.6 units).
    pub expand: Option<f64>,
}

impl Default for PositionScale {
    fn default() -> Self {
        Self { transform: Transform::Identity, limits: (None, None), n_breaks: 5, expand: None }
    }
}

/// A palette for color or fill.
#[derive(Debug, Clone, PartialEq)]
pub enum Palette {
    /// The theme's palette/gradient.
    Theme,
    /// ggplot's default: evenly spaced HCL hues (discrete) / dark-to-light blue (continuous).
    Hue,
    /// Viridis family: "viridis", "magma", "inferno", "plasma", "cividis".
    Viridis(&'static str),
    /// ColorBrewer palette by name, e.g. "Set1", "Blues", "RdBu".
    Brewer(&'static str),
    /// Two-color gradient (continuous only; discrete samples it).
    Gradient { low: String, high: String },
    /// Diverging gradient around a midpoint.
    Gradient2 { low: String, mid: String, high: String, midpoint: f64 },
    Manual(Vec<String>),
}

impl Palette {
    pub fn name(&self) -> String {
        match self {
            Palette::Theme => "theme".into(),
            Palette::Hue => "ggplot hue".into(),
            Palette::Viridis(o) => format!("viridis: {o}"),
            Palette::Brewer(n) => format!("brewer: {n}"),
            Palette::Gradient { .. } => "gradient".into(),
            Palette::Gradient2 { .. } => "diverging gradient".into(),
            Palette::Manual(_) => "manual".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scales {
    pub x: PositionScale,
    pub y: PositionScale,
    pub color: Palette,
    pub fill: Palette,
    /// Radius range (ggplot size units) for a numeric column mapped to size.
    pub size_range: (f64, f64),
    pub alpha_range: (f64, f64),
}

impl Default for Scales {
    fn default() -> Self {
        Self {
            x: PositionScale::default(),
            y: PositionScale::default(),
            color: Palette::Theme,
            fill: Palette::Theme,
            size_range: (1.0, 6.0),
            alpha_range: (0.1, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theta {
    X,
    Y,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Coord {
    Cartesian {
        /// Swap x and y on the page (coord_flip).
        flip: bool,
        /// Fixed aspect ratio: units of y per unit of x on the page (coord_fixed).
        ratio: Option<f64>,
        /// Zoom limits in data units; data outside is kept but clipped (coord_cartesian(xlim, ylim)).
        xlim: (Option<f64>, Option<f64>),
        ylim: (Option<f64>, Option<f64>),
    },
    /// coord_polar: one position becomes the angle, the other the radius.
    Polar { theta: Theta },
}

impl Default for Coord {
    fn default() -> Self {
        Coord::Cartesian { flip: false, ratio: None, xlim: (None, None), ylim: (None, None) }
    }
}

impl Coord {
    pub fn is_flipped(&self) -> bool {
        matches!(self, Coord::Cartesian { flip: true, .. })
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FacetScales {
    #[default]
    Fixed,
    FreeX,
    FreeY,
    Free,
}

impl FacetScales {
    pub const ALL: [FacetScales; 4] = [FacetScales::Fixed, FacetScales::FreeX, FacetScales::FreeY, FacetScales::Free];

    pub fn name(self) -> &'static str {
        match self {
            FacetScales::Fixed => "fixed",
            FacetScales::FreeX => "free x",
            FacetScales::FreeY => "free y",
            FacetScales::Free => "free",
        }
    }

    pub fn free_x(self) -> bool {
        matches!(self, FacetScales::FreeX | FacetScales::Free)
    }

    pub fn free_y(self) -> bool {
        matches!(self, FacetScales::FreeY | FacetScales::Free)
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Facet {
    #[default]
    None,
    /// facet_wrap: one panel per value of `column`, wrapped into rows.
    Wrap { column: String, ncol: Option<usize>, scales: FacetScales },
    /// facet_grid: rows by one column, columns by another.
    Grid { rows: Option<String>, cols: Option<String>, scales: FacetScales },
}

impl Facet {
    pub fn columns(&self) -> Vec<&str> {
        match self {
            Facet::None => vec![],
            Facet::Wrap { column, .. } => vec![column],
            Facet::Grid { rows, cols, .. } => rows.iter().chain(cols).map(String::as_str).collect(),
        }
    }

    pub fn scales(&self) -> FacetScales {
        match self {
            Facet::None => FacetScales::Fixed,
            Facet::Wrap { scales, .. } | Facet::Grid { scales, .. } => *scales,
        }
    }
}

/// Text around the plot. `None` axis/legend titles use the column (or stat) name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Labels {
    pub title: String,
    pub subtitle: String,
    pub caption: String,
    pub x: Option<String>,
    pub y: Option<String>,
    pub color: Option<String>,
    pub fill: Option<String>,
    pub size: Option<String>,
    pub alpha: Option<String>,
    pub shape: Option<String>,
    pub linetype: Option<String>,
}

impl Labels {
    pub fn legend(&self, channel: Channel) -> Option<&str> {
        match channel {
            Channel::Color => self.color.as_deref(),
            Channel::Fill => self.fill.as_deref(),
            Channel::Size => self.size.as_deref(),
            Channel::Alpha => self.alpha.as_deref(),
            Channel::Shape => self.shape.as_deref(),
            Channel::Linetype => self.linetype.as_deref(),
            _ => None,
        }
    }

    pub fn legend_mut(&mut self, channel: Channel) -> Option<&mut Option<String>> {
        match channel {
            Channel::Color => Some(&mut self.color),
            Channel::Fill => Some(&mut self.fill),
            Channel::Size => Some(&mut self.size),
            Channel::Alpha => Some(&mut self.alpha),
            Channel::Shape => Some(&mut self.shape),
            Channel::Linetype => Some(&mut self.linetype),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlotSpec {
    /// Plot-level mapping, inherited by every layer.
    pub aes: Aes,
    pub layers: Vec<Layer>,
    pub scales: Scales,
    pub coord: Coord,
    pub facet: Facet,
    pub labels: Labels,
    pub theme: Theme,
    pub width: f64,
    pub height: f64,
}

impl Default for PlotSpec {
    fn default() -> Self {
        Self {
            aes: Aes::default(),
            layers: vec![Layer::new(Geom::Point)],
            scales: Scales::default(),
            coord: Coord::default(),
            facet: Facet::default(),
            labels: Labels::default(),
            theme: Theme::default(),
            width: 640.0,
            height: 440.0,
        }
    }
}

impl PlotSpec {
    /// A spec with one layer of `geom` and the given plot-level mapping.
    pub fn new(geom: Geom, aes: Aes) -> Self {
        Self { aes, layers: vec![Layer::new(geom)], ..Self::default() }
    }

    /// Required channels some layer still lacks a column for (plot-level view).
    pub fn missing(&self) -> Vec<Channel> {
        let mut out: Vec<Channel> = Vec::new();
        for l in &self.layers {
            for c in l.missing(&self.aes) {
                if !out.contains(&c) {
                    out.push(c);
                }
            }
        }
        out
    }

    /// The channel shown along the page's horizontal axis (y under coord_flip or a polar
    /// coord with theta = y), and the one shown vertically.
    pub fn horizontal_channel(&self) -> Channel {
        let swap = match self.coord {
            Coord::Cartesian { flip, .. } => flip,
            Coord::Polar { theta } => theta == Theta::Y,
        };
        if swap { Channel::Y } else { Channel::X }
    }

    pub fn vertical_channel(&self) -> Channel {
        if self.horizontal_channel() == Channel::X { Channel::Y } else { Channel::X }
    }

    /// Whether any layer uses `channel`.
    pub fn uses(&self, channel: Channel) -> bool {
        self.layers.iter().any(|l| l.geom.uses(channel))
    }

    /// Whether every layer that uses `channel` would accept this column type (and at least one uses it).
    pub fn accepts(&self, channel: Channel, numeric: bool) -> bool {
        let users: Vec<&Layer> = self.layers.iter().filter(|l| l.geom.uses(channel)).collect();
        !users.is_empty() && users.iter().all(|l| l.geom.accepts(channel, numeric))
    }
}
