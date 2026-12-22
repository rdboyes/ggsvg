# ggsvg

A desktop GUI for making SVG charts from CSV files, built on a small grammar-of-graphics–style rendering library.

```
cargo run -p ggsvg-app [-- path/to/data.csv]
```

Open a CSV with **File → Open CSV** (Ctrl+O) or drag it onto the window, then **File → Export SVG** (Ctrl+S) when done.

## Using it

- **Column pills** across the top show every column in the file: `#` for numeric, `Aa` for text. A pill is grey until it's used, then highlighted with badges for what it's mapped to.
  - Nothing is assigned when a file opens. Until every layer has its required columns (e.g. x and y for points, x for a histogram, x/ymin/ymax for error bars), the canvas shows a drop box for each; drag a pill into it.
  - Drag a pill onto the **horizontal or vertical axis** to plot it there.
  - Drag a pill over the **plot area**. Boxes fade in for each aesthetic some layer uses (color, fill, alpha, size, shape, line type, label, group, weight) and for **facet**. Drop on one to map the column. Boxes the column can't be used for are dimmed.
  - Drop a pill on a **facet strip** to facet by it.
  - Right-click a pill to assign or unassign it without dragging.
- **Click any part of the chart** to edit it in the right sidebar:
  - **title, subtitle or caption:** the labels;
  - **an axis:** column, label, scale transform, limits, breaks and expansion, and zoom;
  - **the plot area:** the selected layer's geom, position, per-layer mappings (inherit the plot's, none, or its own column), constants such as color, size and line type, and stat settings such as bins, bandwidth, smoothing method, whisker length and intercepts;
  - **the legend:** titles, palettes, and size or alpha ranges;
  - **a strip:** facet options.
- The **left sidebar** holds options for the whole chart: the layer list (add, reorder, remove), theme and legend position, coordinate system, facets, canvas size, and a data preview.

## Features

ggsvg follows ggplot2's behavior: the same stats and defaults, surfaced through the GUI.

- **Layers:** any number, drawn in order. Each layer inherits the plot-level mapping and can override or drop channels.
- **Geoms:** point, jitter, count, line, path, step, area, ribbon, bar, col, histogram, freqpoly, density, boxplot, violin, smooth, text, label, tile, rect, bin2d, segment, hline, vline, abline, errorbar, linerange, pointrange, crossbar, rug, qq, ecdf.
- **Stats** match R:
  - bins: ggplot's 30-bin boundary rule, right-closed;
  - density: Gaussian kernel with `bw.nrd0`, 512 points;
  - boxplot: type-7 quantiles, 1.5×IQR whiskers;
  - smooth: lm with a t-based band, or loess with span 0.75, degree 2; auto picks loess under 1000 points;
  - also count, sum, 2D bins, ECDF, normal Q–Q, and mean ± SE.
- **Positions:** identity, stack, fill, dodge, jitter (seeded, so reproducible) and nudge.
- **Axes:** text columns give discrete axes; groups come from the interaction of discrete variables, or from an explicit group column.
- **Scales:**
  - position transforms (log10, sqrt, reverse), limits, breaks and expansion;
  - color/fill palettes: theme, ggplot hue, viridis family, ColorBrewer, gradient, and diverging gradient;
  - shape and line-type palettes, plus size and alpha ranges;
  - legends are merged when scales share a title and levels.
- **Coordinates:** cartesian with zoom limits and an optional fixed ratio, flipped, and polar (angle = x or y).
- **Facets:** wrap or grid, with fixed or free scales and strip labels.
- **Themes:** Light, Dark, Minimal, Classic, Gray, News (broadcast-news style) and Finance (financial-paper style). The legend can go right, left, top, bottom or nowhere.
- Exported SVGs are self-contained, with inline attributes, a viewBox, and no external CSS.

## Layout

| Crate | What |
|---|---|
| `crates/ggsvg-core` | `render(&PlotSpec, &DataFrame) -> String`, with no GUI dependencies. The pipeline mirrors `ggplot_build`: `build.rs` handles facets, mappings, groups, transforms, then `stat/`, `position.rs`, trained scales and mapped aesthetics; then `render.rs` lays out the page using `coord.rs`, `draw.rs` (geoms and legend keys) and `guide.rs` (legends). `render_with_layout` also returns where each chart element was drawn, for hit-testing. |
| `crates/ggsvg-app` | eframe/egui GUI. The preview is rasterized with resvg. |

Example data lives in `examples/data/`.

## Development

```
cargo test                 # unit tests + SVG snapshot tests (insta); every snapshot is also parsed by usvg
cargo clippy --workspace
# render a CSV to SVG+PNG without the GUI:
MAP="x=body_mass_g,fill=species" GEOM=Histogram FACET=wrap:species THEME=dark \
  cargo run -p ggsvg-app --example snapshot -- examples/data/mixed.csv /tmp/out
# (see examples/snapshot.rs for COORD, POSITION, XTRANS/YTRANS, PALETTE, LEGEND, TITLE, …)
```

To accept changed snapshots, run `cargo insta review`, or `INSTA_UPDATE=always cargo test`.
