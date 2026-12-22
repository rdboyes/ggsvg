# ggsvg

A desktop GUI for making SVG charts from CSV files, built on a small grammar-of-graphics–style rendering library.

```
cargo run -p ggsvg-app [-- path/to/data.csv]
```

Open a CSV with **File → Open CSV** (Ctrl+O) or drag it onto the window, then **File → Export SVG** (Ctrl+S) when done.

## Using it

- **Column pills** across the top show every column in the file: `#` for numeric, `Aa` for text. A pill is grey until it's used, then highlighted with badges for what it's mapped to.
  - Nothing is assigned when a file opens. Until the chart's required columns are set (x, plus y for scatter and line charts), the canvas shows a drop box for each; drag a pill into it.
  - Drag a pill onto the **x or y axis** to plot it.
  - Drag a pill over the **plot area**. Boxes for color, alpha and size fade in; drop on one to map the column to it. Boxes the column can't be used for are dimmed.
  - Right-click a pill to assign or unassign it without dragging.
- **Click any part of the chart** (title, an axis, the plot area or the legend) to edit its options in the right sidebar.
- The **left sidebar** holds options for the whole chart: chart type, theme, canvas size, and a data preview.

## Features

- **Charts:** scatter, line (one line per color group), and histogram (stacked by a text color column).
- **Mappings:** pick any numeric column for x and y. Color can be mapped to a numeric column (gradient) or a text column (palette). Alpha and size map to numeric columns. Each one can also be a constant.
- **Themes:** Light, Dark, Minimal, Classic, Gray, News (broadcast-news style: big bold title, horizontal grid, heavy baseline, legend on top) and Finance (financial-paper style: salmon background, y labels on the right, legend on top).
- Title, axis labels, and canvas size are editable. A legend appears for each mapped aesthetic.
- Exported SVGs are self-contained, with inline attributes, a viewBox, and no external CSS.

## Layout

| Crate | What |
|---|---|
| `crates/ggsvg-core` | `render(&PlotSpec, &DataFrame) -> String`. CSV loading, scales, geoms, legends, themes. No GUI dependencies. `render_with_layout` also returns where each chart element was drawn, for hit-testing. |
| `crates/ggsvg-app` | eframe/egui GUI. The preview is rasterized with resvg. |

Example data lives in `examples/data/`.

## Development

```
cargo test                 # unit tests + SVG snapshot tests (insta); every snapshot is also parsed by usvg
cargo clippy --workspace
# render a CSV to SVG+PNG without the GUI:
COLOR=species GEOM=histogram THEME=dark cargo run -p ggsvg-app --example snapshot -- examples/data/mixed.csv /tmp/out body_mass_g
```

To accept changed snapshots, run `cargo insta review`, or `INSTA_UPDATE=always cargo test`.
