# ggsvg

A desktop GUI for making SVG charts from CSV files, built on a small grammar-of-graphics–style rendering library.

## Download

Get the file for your computer from the [latest release](https://github.com/rdboyes/ggsvg/releases/latest). Nothing else needs to be installed.

| System | File | To start it |
|---|---|---|
| Windows | `ggsvg-windows-x86_64.zip` | Unzip it and open `ggsvg.exe`. If Windows says it protected your PC, choose **More info**, then **Run anyway**. |
| macOS 11 or later | `ggsvg-macos.dmg` | Open it and drag ggsvg to Applications. The first time, macOS refuses to open it: go to **System Settings → Privacy & Security** and choose **Open Anyway**. |
| Linux (x86-64, from about 2022) | `ggsvg-linux-x86_64.AppImage` | Make it executable (`chmod +x`) and open it. If it doesn't start, use the program in `ggsvg-linux-x86_64.tar.gz`. |

The warnings appear because the app is not signed with a paid certificate.

With [Rust](https://rustup.rs) installed, you can also run it from the source:

```
cargo run -p ggsvg-app [-- path/to/data.csv]
```

## Getting started

Open a CSV with **Open…** (Ctrl+O) or drop it onto the window, then **Export SVG** (Ctrl+S) when done, or take the chart along as R, Python or Julia code.

## Using it

The interface uses plain names; hover over anything to see its ggplot2 term.

- **Columns** (left) lists every column in the file: `#` for numbers, `Aa` for text. Drag one onto the chart, or click it to choose what to use it for. Badges show where a column is used; click a badge to stop using it there. **View data** shows the rows.
- **Starting out:** nothing is assigned when a file opens. Pick a chart type, then fill the box for each column it needs, by dragging or by clicking the box. The same screen comes back if a chart can't be drawn, with the reason.
- **Dragging onto a chart:**
  - Drop on the **horizontal or vertical axis** to plot the column there.
  - Over the **plot area**, boxes fade in for each thing some layer can show (color, fill, opacity, size, shape, line style, text, group, weight) and for **panels**. Boxes the column can't be used for are dimmed.
  - Drop on a **panel's heading** to split by that column instead.
- **Layers** (left) are listed with the topmost first. Add, reorder, duplicate (right-click) or remove them.
- **Chart tab** (right) has options for the whole chart: titles, style and legend position, panels, axes and shape, and size.
- **Selection tab** (right) has options for one part. **Click any part of the chart** to go to it, or use the buttons at the top of the tab:
  - **an axis:** column, title, scale, tick marks, range and zoom;
  - **a layer:** chart type, its columns (the chart's, none, or its own), appearance such as color, size and line style, and settings such as bins, smoothing, whisker length and intercepts;
  - **the legend:** titles, palettes, and size or opacity ranges;
  - **titles** and **panels**, as in the Chart tab.
- **Code tab** (right) shows the chart as a script, which follows every change. Choose R, Python or Julia, then **Copy** or **Save** it. See [Code](#code).
- **Narrow windows** put the two side panels under the chart instead.
- **Shortcuts:** Ctrl+Z undoes, Ctrl+Shift+Z or Ctrl+Y redoes, Esc deselects.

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

## Code

The Code tab writes scripts that read the same CSV and reproduce the chart, including its style, palette and size:

| Language | Library | Not possible there |
|---|---|---|
| R | ggplot2 (tested with 4.0), readr, scales | Nothing except a fixed ratio on swapped axes |
| Python | plotnine (tested with 0.15), pandas; statsmodels for straight smooth lines and scikit-misc for curved ones | Circular axes, a vertical axis on the right, 2D bins filled by a column |
| Julia | TidierPlots **1.1 or later**, CSV, DataFrames | Circular axes for some chart types, smoothness of densities, weights except for bar counts, a legend for opacity |

- When a library can't do something, the script leaves it out and still runs. The tab lists what differs, and so does a comment at the top of the script.
- Small differences remain, such as the spacing of tick marks, legend layout, and fonts.
- The CSV is read by its full path. Change it if you share the script.

## Layout

| Crate | What |
|---|---|
| `crates/ggsvg-core` | `render(&PlotSpec, &DataFrame) -> String`, with no GUI dependencies. The pipeline mirrors `ggplot_build`: `build.rs` handles facets, mappings, groups, transforms, then `stat/`, `position.rs`, trained scales and mapped aesthetics; then `render.rs` lays out the page using `coord.rs`, `draw.rs` (geoms and legend keys) and `guide.rs` (legends). `render_with_layout` also returns where each chart element was drawn, for hit-testing. `code::generate` writes a chart as a script: `code/ggplot.rs` for R and Python, `code/tidier.rs` for Julia. |
| `crates/ggsvg-app` | eframe/egui GUI. The preview is rasterized with resvg. `src/tests.rs` drives the window with simulated input. The bundled Inter font is under the SIL Open Font License (`assets/Inter-LICENSE.txt`). |

Example data lives in `examples/data/`.

## Development

```
cargo test                 # unit tests + SVG snapshot tests (insta); every snapshot is also parsed by usvg
cargo clippy --workspace
# pictures of the app window in its main states (needs a GPU or software renderer):
mkdir -p /tmp/shots && SHOTS=/tmp/shots cargo test -p ggsvg-app -- --ignored
# render a CSV to SVG+PNG without the GUI:
MAP="x=body_mass_g,fill=species" GEOM=Histogram FACET=wrap:species THEME=dark \
  cargo run -p ggsvg-app --example snapshot -- examples/data/mixed.csv /tmp/out
# (see examples/snapshot.rs for COORD, POSITION, XTRANS/YTRANS, PALETTE, LEGEND, TITLE, …)
```

To accept changed snapshots, run `cargo insta review`, or `INSTA_UPDATE=always cargo test`.

### Releasing

1. Set the new version in `crates/ggsvg-app/Cargo.toml`, run `cargo build` to update `Cargo.lock`, and commit both.
2. To try the downloads first, run the **Release** workflow by hand from the Actions tab on GitHub. They are attached to that run.
3. Push a tag with the same version, such as `git tag v0.1.0 && git push origin v0.1.0`. `.github/workflows/release.yml` tests, builds for all three systems, and publishes the release.

## License

[MIT](LICENSE). The Inter font is under the [SIL Open Font License](crates/ggsvg-app/assets/Inter-LICENSE.txt).
