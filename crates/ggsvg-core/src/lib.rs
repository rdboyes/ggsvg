//! ggsvg-core: turn a [`PlotSpec`] plus a [`DataFrame`] into a self-contained SVG string.

pub mod color;
pub mod data;
pub mod geom;
pub mod layout;
mod legend;
mod mapping;
mod render;
pub mod scale;
pub mod spec;
mod svg;
pub mod theme;

pub use data::{Column, ColumnData, DataFrame};
pub use layout::{Element, Layout, Rect};
pub use render::{render, render_with_layout};
pub use spec::{Aes, Channel, Constants, Geom, PlotSpec};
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
    #[error("{0}")]
    Unsupported(&'static str),
    #[error("no rows have values for all mapped columns")]
    NoValidRows,
}

pub type Result<T> = std::result::Result<T, Error>;
