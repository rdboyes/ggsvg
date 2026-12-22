//! Color palettes: ggplot's HCL hues, viridis and ColorBrewer, plus palette evaluation.

use crate::color::{Rgb, sample};
use crate::spec::Palette;
use crate::theme::Theme;

/// HCL (polar CIE-Luv) to hex, as R's `hcl()`.
pub fn hcl(h: f64, c: f64, l: f64) -> String {
    let (h, c, l) = (h.to_radians(), c, l);
    let (u, v) = (c * h.cos(), c * h.sin());
    // D65 white point.
    let (xn, yn, zn) = (95.047, 100.0, 108.883);
    let un = 4.0 * xn / (xn + 15.0 * yn + 3.0 * zn);
    let vn = 9.0 * yn / (xn + 15.0 * yn + 3.0 * zn);
    if l <= 0.0 {
        return "#000000".into();
    }
    let y = if l > 8.0 { yn * ((l + 16.0) / 116.0).powi(3) } else { yn * l / 903.3 };
    let up = u / (13.0 * l) + un;
    let vp = v / (13.0 * l) + vn;
    let x = 9.0 * y * up / (4.0 * vp);
    let z = -x / 3.0 - 5.0 * y + 3.0 * y / vp;
    let (x, y, z) = (x / 100.0, y / 100.0, z / 100.0);
    let lin = [3.240479 * x - 1.537150 * y - 0.498535 * z, -0.969256 * x + 1.875992 * y + 0.041556 * z, 0.055648 * x - 0.204043 * y + 1.057311 * z];
    let g = |c: f64| {
        let c = if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (c.clamp(0.0, 1.0) * 255.0).round() as u8
    };
    Rgb(g(lin[0]), g(lin[1]), g(lin[2])).hex()
}

/// ggplot's default discrete palette (`scales::hue_pal()`): h from 15 to 375, c = 100, l = 65.
pub fn hue(n: usize) -> Vec<String> {
    match n {
        0 => vec![],
        1 => vec![hcl(15.0, 100.0, 65.0)],
        _ => {
            // The full circle would repeat the first hue, so stop one step short.
            let end = 375.0 - 360.0 / n as f64;
            (0..n).map(|i| hcl(15.0 + (end - 15.0) * i as f64 / (n - 1) as f64, 100.0, 65.0)).collect()
        }
    }
}

fn strings(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

pub const VIRIDIS_OPTIONS: [&str; 5] = ["viridis", "magma", "inferno", "plasma", "cividis"];

pub fn viridis_stops(option: &str) -> Vec<String> {
    strings(match option {
        "magma" => &["#000004", "#1c1044", "#4f127b", "#812581", "#b5367a", "#e55064", "#fb8761", "#fec287", "#fcfdbf"],
        "inferno" => &["#000004", "#1f0c48", "#550f6d", "#88226a", "#ba3655", "#e35932", "#f98c0a", "#f9c932", "#fcffa4"],
        "plasma" => &["#0d0887", "#47039f", "#7301a8", "#9c179e", "#bd3786", "#d8576b", "#ed7953", "#fa9e3b", "#fdc926", "#f0f921"],
        "cividis" => &["#00204d", "#00336f", "#39486b", "#575c6d", "#707173", "#8a8779", "#a69d75", "#c4b56c", "#e4cf5b", "#ffea46"],
        _ => &["#440154", "#482878", "#3e4a89", "#31688e", "#26828e", "#1f9e89", "#35b779", "#6dcd59", "#b4de2c", "#fde725"],
    })
}

/// (name, kind, colors); kind is "qual", "seq" or "div".
pub const BREWER: [(&str, &str, &[&str]); 18] = [
    ("Set1", "qual", &["#e41a1c", "#377eb8", "#4daf4a", "#984ea3", "#ff7f00", "#ffff33", "#a65628", "#f781bf", "#999999"]),
    ("Set2", "qual", &["#66c2a5", "#fc8d62", "#8da0cb", "#e78ac3", "#a6d854", "#ffd92f", "#e5c494", "#b3b3b3"]),
    ("Set3", "qual", &["#8dd3c7", "#ffffb3", "#bebada", "#fb8072", "#80b1d3", "#fdb462", "#b3de69", "#fccde5", "#d9d9d9", "#bc80bd", "#ccebc5", "#ffed6f"]),
    ("Dark2", "qual", &["#1b9e77", "#d95f02", "#7570b3", "#e7298a", "#66a61e", "#e6ab02", "#a6761d", "#666666"]),
    ("Paired", "qual", &["#a6cee3", "#1f78b4", "#b2df8a", "#33a02c", "#fb9a99", "#e31a1c", "#fdbf6f", "#ff7f00", "#cab2d6", "#6a3d9a", "#ffff99", "#b15928"]),
    ("Pastel1", "qual", &["#fbb4ae", "#b3cde3", "#ccebc5", "#decbe4", "#fed9a6", "#ffffcc", "#e5d8bd", "#fddaec", "#f2f2f2"]),
    ("Accent", "qual", &["#7fc97f", "#beaed4", "#fdc086", "#ffff99", "#386cb0", "#f0027f", "#bf5b17", "#666666"]),
    ("Blues", "seq", &["#f7fbff", "#deebf7", "#c6dbef", "#9ecae1", "#6baed6", "#4292c6", "#2171b5", "#08519c", "#08306b"]),
    ("Greens", "seq", &["#f7fcf5", "#e5f5e0", "#c7e9c0", "#a1d99b", "#74c476", "#41ab5d", "#238b45", "#006d2c", "#00441b"]),
    ("Reds", "seq", &["#fff5f0", "#fee0d2", "#fcbba1", "#fc9272", "#fb6a4a", "#ef3b2c", "#cb181d", "#a50f15", "#67000d"]),
    ("Oranges", "seq", &["#fff5eb", "#fee6ce", "#fdd0a2", "#fdae6b", "#fd8d3c", "#f16913", "#d94801", "#a63603", "#7f2704"]),
    ("Purples", "seq", &["#fcfbfd", "#efedf5", "#dadaeb", "#bcbddc", "#9e9ac8", "#807dba", "#6a51a3", "#54278f", "#3f007d"]),
    ("Greys", "seq", &["#ffffff", "#f0f0f0", "#d9d9d9", "#bdbdbd", "#969696", "#737373", "#525252", "#252525", "#000000"]),
    ("YlOrRd", "seq", &["#ffffcc", "#ffeda0", "#fed976", "#feb24c", "#fd8d3c", "#fc4e2a", "#e31a1c", "#bd0026", "#800026"]),
    ("YlGnBu", "seq", &["#ffffd9", "#edf8b1", "#c7e9b4", "#7fcdbb", "#41b6c4", "#1d91c0", "#225ea8", "#253494", "#081d58"]),
    ("RdBu", "div", &["#67001f", "#b2182b", "#d6604d", "#f4a582", "#fddbc7", "#f7f7f7", "#d1e5f0", "#92c5de", "#4393c3", "#2166ac", "#053061"]),
    ("RdYlBu", "div", &["#a50026", "#d73027", "#f46d43", "#fdae61", "#fee090", "#ffffbf", "#e0f3f8", "#abd9e9", "#74add1", "#4575b4", "#313695"]),
    ("Spectral", "div", &["#9e0142", "#d53e4f", "#f46d43", "#fdae61", "#fee08b", "#ffffbf", "#e6f598", "#abdda4", "#66c2a5", "#3288bd", "#5e4fa2"]),
];

fn brewer(name: &str) -> (&'static str, Vec<String>) {
    let (_, kind, cols) = BREWER.iter().find(|(n, _, _)| *n == name).copied().unwrap_or(BREWER[0]);
    (kind, strings(cols))
}

/// `n` colors spread evenly over a gradient.
fn spread(stops: &[String], n: usize) -> Vec<String> {
    (0..n).map(|i| sample(stops, if n == 1 { 0.5 } else { i as f64 / (n - 1) as f64 })).collect()
}

/// Colors for `n` discrete levels.
pub fn discrete(p: &Palette, theme: &Theme, n: usize) -> Vec<String> {
    let cycle = |v: &[String]| (0..n).map(|i| v[i % v.len().max(1)].clone()).collect();
    match p {
        Palette::Theme => cycle(&theme.palette),
        Palette::Hue => hue(n),
        Palette::Viridis(o) => {
            // Discrete viridis stops just short of the bright end, like viridisLite with end = 1.
            spread(&viridis_stops(o), n)
        }
        Palette::Brewer(name) => {
            let (kind, cols) = brewer(name);
            if kind == "qual" { cycle(&cols) } else { spread(&cols[2.min(cols.len() - 1)..], n) }
        }
        Palette::Gradient { low, high } => spread(&[low.clone(), high.clone()], n),
        Palette::Gradient2 { low, mid, high, .. } => spread(&[low.clone(), mid.clone(), high.clone()], n),
        Palette::Manual(v) if !v.is_empty() => cycle(v),
        Palette::Manual(_) => cycle(&theme.palette),
    }
}

/// A continuous color function over `domain`.
pub fn continuous(p: &Palette, theme: &Theme, domain: (f64, f64), v: f64) -> String {
    let t = |d: (f64, f64)| ((v - d.0) / (d.1 - d.0)).clamp(0.0, 1.0);
    match p {
        Palette::Theme => sample(&theme.gradient, t(domain)),
        Palette::Hue => sample(&strings(&["#132b43", "#56b1f7"]), t(domain)),
        Palette::Viridis(o) => sample(&viridis_stops(o), t(domain)),
        Palette::Brewer(name) => sample(&brewer(name).1, t(domain)),
        Palette::Gradient { low, high } => sample(&[low.clone(), high.clone()], t(domain)),
        Palette::Gradient2 { low, mid, high, midpoint } => {
            let r = (domain.0 - midpoint).abs().max((domain.1 - midpoint).abs()).max(f64::MIN_POSITIVE);
            sample(&[low.clone(), mid.clone(), high.clone()], ((v - midpoint) / (2.0 * r) + 0.5).clamp(0.0, 1.0))
        }
        Palette::Manual(s) if !s.is_empty() => sample(s, t(domain)),
        Palette::Manual(_) => sample(&theme.gradient, t(domain)),
    }
}

/// Stops for drawing a continuous colorbar.
pub fn colorbar_stops(p: &Palette, theme: &Theme, domain: (f64, f64)) -> Vec<String> {
    (0..=10).map(|i| continuous(p, theme, domain, domain.0 + (domain.1 - domain.0) * i as f64 / 10.0)).collect()
}

/// All palettes offered in the GUI, by kind of scale.
pub fn choices(discrete: bool) -> Vec<Palette> {
    let mut v = vec![Palette::Theme, Palette::Hue];
    v.extend(VIRIDIS_OPTIONS.iter().map(|o| Palette::Viridis(o)));
    v.extend(BREWER.iter().filter(|(_, k, _)| discrete || *k != "qual").map(|(n, _, _)| Palette::Brewer(n)));
    if !discrete {
        v.push(Palette::Gradient { low: "#132b43".into(), high: "#56b1f7".into() });
        v.push(Palette::Gradient2 { low: "#832424".into(), mid: "#f7f7f7".into(), high: "#3a3a98".into(), midpoint: 0.0 });
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ggplot_hues() {
        // scales::hue_pal()(3) = "#F8766D" "#00BA38" "#619CFF"
        let h = hue(3);
        let near = |a: &str, b: &str| {
            let (a, b) = (Rgb::parse(a).unwrap(), Rgb::parse(b).unwrap());
            (a.0 as i32 - b.0 as i32).abs() <= 2 && (a.1 as i32 - b.1 as i32).abs() <= 2 && (a.2 as i32 - b.2 as i32).abs() <= 2
        };
        assert!(near(&h[0], "#f8766d") && near(&h[1], "#00ba38") && near(&h[2], "#619cff"), "{h:?}");
    }
}
