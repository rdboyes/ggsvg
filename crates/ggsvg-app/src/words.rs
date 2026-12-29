//! What the interface calls things: a plain label, plus a tooltip giving the ggplot2 term.

use ggsvg_core::spec::SmoothMethod;
use ggsvg_core::{Channel, Element, FacetScales, Geom, LegendPosition, Linetype, Palette, PlotSpec, Position, Shape, Transform};

pub type Words = (&'static str, &'static str);

pub fn channel(c: Channel) -> Words {
    match c {
        Channel::X => ("X axis", "ggplot2: x"),
        Channel::Y => ("Y axis", "ggplot2: y"),
        Channel::Xmin => ("X from", "Left edge. ggplot2: xmin"),
        Channel::Xmax => ("X to", "Right edge. ggplot2: xmax"),
        Channel::Ymin => ("Y from", "Lower end. ggplot2: ymin"),
        Channel::Ymax => ("Y to", "Upper end. ggplot2: ymax"),
        Channel::Xend => ("End x", "Where each segment ends, horizontally. ggplot2: xend"),
        Channel::Yend => ("End y", "Where each segment ends, vertically. ggplot2: yend"),
        Channel::Color => ("Color", "Color of points, lines and outlines. ggplot2: color"),
        Channel::Fill => ("Fill", "Inside color of bars and areas. ggplot2: fill"),
        Channel::Alpha => ("Opacity", "How see-through marks are. ggplot2: alpha"),
        Channel::Size => ("Size", "Size of points or text. ggplot2: size"),
        Channel::Shape => ("Shape", "Shape of points. ggplot2: shape"),
        Channel::Linetype => ("Line style", "Solid, dashed, dotted… ggplot2: linetype"),
        Channel::Label => ("Text", "The words to draw. ggplot2: label"),
        Channel::Group => ("Group", "Draws one line or shape per value, without a legend. ggplot2: group"),
        Channel::Weight => ("Weight", "How much each row counts. ggplot2: weight"),
    }
}

/// A channel's name on a small badge.
pub fn badge(c: Channel) -> &'static str {
    match c {
        Channel::X => "x",
        Channel::Y => "y",
        c => channel(c).0,
    }
}

/// A chart type's label, what it shows, and its ggplot2 name.
pub fn geom(g: Geom) -> (&'static str, &'static str, &'static str) {
    match g {
        Geom::Point => ("Points", "A scatter plot: one point per row", "geom_point"),
        Geom::Jitter => ("Jittered points", "Points nudged at random so they overlap less", "geom_jitter"),
        Geom::Count => ("Counted points", "Bigger points where more rows share a spot", "geom_count"),
        Geom::Line => ("Line", "Connects rows from left to right", "geom_line"),
        Geom::Path => ("Path", "Connects rows in the order they appear in the file", "geom_path"),
        Geom::Step => ("Steps", "A line that moves in stairs", "geom_step"),
        Geom::Area => ("Area", "A line filled down to zero", "geom_area"),
        Geom::Ribbon => ("Ribbon", "A filled band between a lower and an upper value", "geom_ribbon"),
        Geom::Bar => ("Bars (count)", "One bar per category, as tall as its number of rows", "geom_bar"),
        Geom::Col => ("Bars (value)", "Bars whose height comes from a column", "geom_col"),
        Geom::Histogram => ("Histogram", "How many rows fall in each range of a number", "geom_histogram"),
        Geom::Freqpoly => ("Histogram line", "A histogram drawn as a line, good for comparing groups", "geom_freqpoly"),
        Geom::Density => ("Density", "A smoothed histogram", "geom_density"),
        Geom::Boxplot => ("Box plot", "Median, quartiles and outliers", "geom_boxplot"),
        Geom::Violin => ("Violin", "The shape of a distribution, one per category", "geom_violin"),
        Geom::Smooth => ("Trend line", "A fitted line with its confidence band", "geom_smooth"),
        Geom::Text => ("Text", "Writes a column's value at each point", "geom_text"),
        Geom::Label => ("Text box", "Text on a filled box", "geom_label"),
        Geom::Tile => ("Heatmap", "A grid of colored tiles", "geom_tile"),
        Geom::Rect => ("Rectangles", "Boxes given by their four edges", "geom_rect"),
        Geom::Bin2d => ("2D histogram", "A heatmap of how many rows fall in each cell", "geom_bin_2d"),
        Geom::Segment => ("Segments", "Straight lines between two points", "geom_segment"),
        Geom::HLine => ("Horizontal line", "A reference line across the chart", "geom_hline"),
        Geom::VLine => ("Vertical line", "A reference line up the chart", "geom_vline"),
        Geom::ABLine => ("Sloped line", "A reference line with a slope and intercept", "geom_abline"),
        Geom::ErrorBar => ("Error bars", "Capped lines from a lower to an upper value", "geom_errorbar"),
        Geom::LineRange => ("Range lines", "Plain lines from a lower to an upper value", "geom_linerange"),
        Geom::PointRange => ("Point + range", "A point with a line through it", "geom_pointrange"),
        Geom::Crossbar => ("Crossbar", "A box with a line at the middle value", "geom_crossbar"),
        Geom::Rug => ("Rug", "Small ticks along the axes, one per row", "geom_rug"),
        Geom::Qq => ("Q–Q plot", "Compares a column with a normal distribution", "geom_qq"),
        Geom::Ecdf => ("Cumulative", "Share of rows at or below each value", "stat_ecdf"),
    }
}

pub fn position(p: Position) -> Words {
    match p {
        Position::Identity => ("Overlap", "Draw everything where it is. ggplot2: position_identity"),
        Position::Stack => ("Stacked", "ggplot2: position_stack"),
        Position::Fill => ("Stacked to 100%", "Shows shares instead of amounts. ggplot2: position_fill"),
        Position::Dodge => ("Side by side", "ggplot2: position_dodge"),
        Position::Jitter => ("Scattered", "Small random shifts. ggplot2: position_jitter"),
        Position::Nudge => ("Shifted", "Move everything by a fixed amount. ggplot2: position_nudge"),
    }
}

pub fn facet_scales(s: FacetScales) -> Words {
    match s {
        FacetScales::Fixed => ("Same", "Every panel has the same axes. ggplot2: scales = \"fixed\""),
        FacetScales::FreeX => ("Own x", "ggplot2: scales = \"free_x\""),
        FacetScales::FreeY => ("Own y", "ggplot2: scales = \"free_y\""),
        FacetScales::Free => ("Own both", "ggplot2: scales = \"free\""),
    }
}

pub fn transform(t: Transform) -> &'static str {
    match t {
        Transform::Identity => "Linear",
        Transform::Log10 => "Logarithmic (log10)",
        Transform::Sqrt => "Square root",
        Transform::Reverse => "Reversed",
    }
}

pub fn legend_position(p: LegendPosition) -> Words {
    match p {
        LegendPosition::Right => ("Right", ""),
        LegendPosition::Left => ("Left", ""),
        LegendPosition::Top => ("Top", ""),
        LegendPosition::Bottom => ("Bottom", ""),
        LegendPosition::None => ("Hidden", ""),
    }
}

pub fn smooth_method(m: Option<SmoothMethod>) -> Words {
    match m {
        None => ("Automatic", "A curve under 1000 points, otherwise a straight line"),
        Some(SmoothMethod::Lm) => ("Straight", "Linear regression. ggplot2: method = \"lm\""),
        Some(SmoothMethod::Loess) => ("Curved", "Local regression. ggplot2: method = \"loess\""),
    }
}

pub fn shape(s: Shape) -> String {
    capitalize(s.name())
}

pub fn linetype(l: Linetype) -> &'static str {
    match l {
        Linetype::Solid => "Solid",
        Linetype::Dashed => "Dashed",
        Linetype::Dotted => "Dotted",
        Linetype::DotDash => "Dot-dash",
        Linetype::LongDash => "Long dash",
        Linetype::TwoDash => "Two dash",
    }
}

pub fn palette(p: &Palette) -> String {
    match p {
        Palette::Theme => "From style".into(),
        Palette::Hue => "ggplot2 default".into(),
        Palette::Viridis(o) => capitalize(o),
        Palette::Brewer(n) => (*n).into(),
        Palette::Gradient { .. } => "Two colors".into(),
        Palette::Gradient2 { .. } => "Three colors".into(),
        Palette::Manual(_) => "Custom".into(),
    }
}

/// What the options panel calls a part of the chart.
pub fn element(e: Element, spec: &PlotSpec) -> String {
    let axis = |c| if c == Channel::X { "x" } else { "y" };
    match e {
        Element::Title | Element::Subtitle | Element::Caption => "Titles".into(),
        Element::XAxis => format!("Horizontal axis ({})", axis(spec.horizontal_channel())),
        Element::YAxis => format!("Vertical axis ({})", axis(spec.vertical_channel())),
        Element::Panel => "Layer".into(),
        Element::Legend => "Legend".into(),
        Element::Strip => "Panels".into(),
    }
}

pub fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// "a", "a and b", "a, b and c".
pub fn list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [one] => (*one).into(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}
