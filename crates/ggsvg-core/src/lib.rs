//! ggsvg-core: turn a [`PlotSpec`] plus a [`DataFrame`] into a self-contained SVG string.

pub mod build;
pub mod code;
pub mod color;
pub mod coord;
pub mod data;
pub mod draw;
pub mod frame;
mod guide;
pub mod layout;
pub mod palette;
pub mod position;
mod render;
pub mod scale;
pub mod spec;
pub mod stat;
mod svg;
pub mod theme;

pub use data::{Column, ColumnData, DataFrame};
pub use layout::{Element, Layout, Rect};
pub use render::{render, render_with_layout};
pub use spec::{
    Aes, Channel, Coord, Facet, FacetScales, Geom, Labels, Layer, LayerMapping, Linetype, Palette, Params, PlotSpec, Position,
    PositionScale, Scales, Shape, Theta, Transform,
};
pub use theme::{LegendPosition, Theme};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("could not read file: {0}")]
    Io(#[from] std::io::Error),
    #[error("could not parse CSV: {0}")]
    Csv(#[from] csv::Error),
    #[error("the CSV has no data rows")]
    NoData,
    #[error("no column is mapped to {0}")]
    MissingAes(&'static str),
    #[error("column '{0}' not found")]
    MissingColumn(String),
    #[error("column '{0}' is not numeric")]
    NotNumeric(String),
    #[error("column '{column}' can't be used for {channel} in a {geom} layer")]
    Mismatch { column: String, channel: &'static str, geom: &'static str },
    #[error("{0}")]
    Unsupported(&'static str),
    #[error("no rows have values for all mapped columns")]
    NoValidRows,
}

pub type Result<T> = std::result::Result<T, Error>;
