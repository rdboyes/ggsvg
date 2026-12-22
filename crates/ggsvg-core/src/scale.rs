/// A linear map from a data domain onto a pixel range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinearScale {
    pub domain: (f64, f64),
    pub range: (f64, f64),
}

impl LinearScale {
    pub fn map(&self, v: f64) -> f64 {
        let (d0, d1) = self.domain;
        let (r0, r1) = self.range;
        r0 + (v - d0) / (d1 - d0) * (r1 - r0)
    }
}

/// Min and max of the finite values, widened if they are equal.
pub fn extent(values: impl IntoIterator<Item = f64>) -> Option<(f64, f64)> {
    let (lo, hi) = values
        .into_iter()
        .filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| (lo.min(v), hi.max(v)));
    if lo > hi {
        return None;
    }
    if lo == hi {
        let pad = if lo == 0.0 { 1.0 } else { lo.abs() * 0.1 };
        return Some((lo - pad, hi + pad));
    }
    Some((lo, hi))
}

/// Pads a domain by `frac` of its width on each side.
pub fn expand((lo, hi): (f64, f64), frac: f64) -> (f64, f64) {
    let pad = (hi - lo) * frac;
    (lo - pad, hi + pad)
}

/// A "nice" tick step (1, 2 or 5 × 10^n) giving roughly `target` ticks over the span.
pub fn nice_step(span: f64, target: usize) -> f64 {
    let raw = span / target.max(1) as f64;
    let mag = 10f64.powf(raw.log10().floor());
    let norm = raw / mag;
    let nice = if norm < 1.5 {
        1.0
    } else if norm < 3.0 {
        2.0
    } else if norm < 7.0 {
        5.0
    } else {
        10.0
    };
    nice * mag
}

/// Tick positions inside `domain`.
pub fn ticks((lo, hi): (f64, f64), target: usize) -> Vec<f64> {
    let step = nice_step(hi - lo, target);
    let first = (lo / step).ceil() as i64;
    let last = (hi / step).floor() as i64;
    (first..=last).map(|i| i as f64 * step).collect()
}

/// Formats a tick label with as many decimals as the step needs.
pub fn format_tick(v: f64, step: f64) -> String {
    let decimals = (-step.log10().floor()).max(0.0) as usize;
    let s = format!("{v:.decimals$}");
    if s.starts_with('-') && s.trim_start_matches(['-', '0', '.']).is_empty() {
        s[1..].to_owned() // avoid "-0"
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_ticks() {
        assert_eq!(ticks((0.0, 10.0), 5), [0.0, 2.0, 4.0, 6.0, 8.0, 10.0]);
        assert_eq!(ticks((-3.2, 47.0), 5), [0.0, 10.0, 20.0, 30.0, 40.0]);
        assert_eq!(nice_step(1.0, 5), 0.2);
    }

    #[test]
    fn tick_labels() {
        assert_eq!(format_tick(0.2 + 0.1, 0.1), "0.3");
        assert_eq!(format_tick(20.0, 10.0), "20");
        assert_eq!(format_tick(-0.0, 1.0), "0");
    }

    #[test]
    fn extent_handles_constant_and_nan() {
        assert_eq!(extent([f64::NAN, 2.0, 5.0]), Some((2.0, 5.0)));
        assert_eq!(extent([0.0, 0.0]), Some((-1.0, 1.0)));
        assert_eq!(extent([f64::NAN]), None);
    }

    #[test]
    fn linear_map() {
        let s = LinearScale { domain: (0.0, 10.0), range: (100.0, 0.0) };
        assert_eq!(s.map(2.5), 75.0);
    }
}

/// Formats a number compactly: up to 6 significant digits, no trailing zeros.
pub fn format_number(v: f64) -> String {
    if !v.is_finite() {
        return String::new();
    }
    if v != 0.0 && (v.abs() >= 1e7 || v.abs() < 1e-4) {
        return format!("{v:.3e}");
    }
    let s = format!("{:.6}", v);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

use crate::spec::{PositionScale, Transform};

/// A trained x or y scale: what part of the (transformed) data space the panel shows, and its breaks.
#[derive(Debug, Clone, PartialEq)]
pub struct PosScale {
    /// Level names, for a discrete scale (positions 1..=n).
    pub levels: Option<Vec<String>>,
    pub transform: Transform,
    /// Visible range in transformed units, after expansion.
    pub range: (f64, f64),
    /// Break positions (transformed units) and their labels.
    pub breaks: Vec<f64>,
    pub labels: Vec<String>,
}

impl PosScale {
    /// 0..1 position within the range; infinities map to the edges (as ggplot draws `Inf`).
    pub fn norm(&self, v: f64) -> f64 {
        if v == f64::NEG_INFINITY {
            return 0.0;
        }
        if v == f64::INFINITY {
            return 1.0;
        }
        (v - self.range.0) / (self.range.1 - self.range.0)
    }

    pub fn is_discrete(&self) -> bool {
        self.levels.is_some()
    }
}

fn widen((lo, hi): (f64, f64)) -> (f64, f64) {
    if lo < hi {
        (lo, hi)
    } else if lo == hi {
        let pad = if lo == 0.0 { 1.0 } else { lo.abs() * 0.1 };
        (lo - pad, hi + pad)
    } else {
        (0.0, 1.0)
    }
}

/// Breaks in transformed units for a continuous scale showing `range` (transformed units).
fn continuous_breaks(t: Transform, range: (f64, f64), n: usize) -> (Vec<f64>, Vec<String>) {
    let (a, b) = (t.inverse(range.0), t.inverse(range.1));
    let (lo, hi) = (a.min(b), a.max(b));
    let data_breaks: Vec<f64> = match t {
        Transform::Log10 => {
            let (e0, e1) = (range.0.ceil() as i32, range.1.floor() as i32);
            let powers: Vec<f64> = (e0..=e1).map(|e| 10f64.powi(e)).collect();
            if powers.len() >= 2 {
                powers
            } else {
                let mut v: Vec<f64> = Vec::new();
                for e in (range.0.floor() as i32)..=(range.1.ceil() as i32) {
                    for m in [1.0, 2.0, 5.0] {
                        let x = m * 10f64.powi(e);
                        if x >= lo && x <= hi {
                            v.push(x);
                        }
                    }
                }
                if v.len() >= 2 { v } else { ticks((lo, hi), n) }
            }
        }
        Transform::Sqrt => ticks((lo.max(0.0), hi), n),
        _ => ticks((lo, hi), n),
    };
    let step = data_breaks.windows(2).map(|w| (w[1] - w[0]).abs()).fold(f64::INFINITY, f64::min);
    let labels = data_breaks
        .iter()
        .map(|&v| if t == Transform::Log10 || !step.is_finite() { format_number(v) } else { format_tick(v, step) })
        .collect();
    (data_breaks.iter().map(|&v| t.apply(v)).collect(), labels)
}

/// Trains a continuous scale on the (transformed) data range. `zoom` (data units) overrides it.
pub fn train_continuous(data: Option<(f64, f64)>, spec: &PositionScale, zoom: (Option<f64>, Option<f64>)) -> PosScale {
    let t = spec.transform;
    let mut r = data.unwrap_or((0.0, 1.0));
    // User limits fix the range ends; coord zoom overrides both.
    let fix = |r: &mut (f64, f64), lim: (Option<f64>, Option<f64>)| {
        let conv: Vec<f64> = [lim.0, lim.1].iter().map(|v| v.map_or(f64::NAN, |v| t.apply(v))).collect();
        let (a, b) = (conv[0], conv[1]);
        let (a, b) = if t == Transform::Reverse { (b, a) } else { (a, b) };
        if a.is_finite() {
            r.0 = a;
        }
        if b.is_finite() {
            r.1 = b;
        }
    };
    fix(&mut r, spec.limits);
    fix(&mut r, zoom);
    let r = widen(r);
    let mult = spec.expand.unwrap_or(0.05);
    let pad = (r.1 - r.0) * mult;
    let range = (r.0 - pad, r.1 + pad);
    let (breaks, labels) = continuous_breaks(t, range, spec.n_breaks);
    let keep: Vec<usize> = (0..breaks.len()).filter(|&i| breaks[i] >= range.0 - 1e-9 && breaks[i] <= range.1 + 1e-9).collect();
    PosScale {
        levels: None,
        transform: t,
        range,
        breaks: keep.iter().map(|&i| breaks[i]).collect(),
        labels: keep.iter().map(|&i| labels[i].clone()).collect(),
    }
}

/// Trains a discrete scale: levels at 1..=n, widened by 0.6 units (or `expand` units) and by any
/// continuous extent drawn on it (e.g. bar edges).
pub fn train_discrete(levels: Vec<String>, continuous: Option<(f64, f64)>, spec: &PositionScale) -> PosScale {
    let n = levels.len().max(1) as f64;
    let add = spec.expand.unwrap_or(0.6);
    let (mut lo, mut hi) = (1.0 - add, n + add);
    if let Some((a, b)) = continuous {
        lo = lo.min(a);
        hi = hi.max(b);
    }
    PosScale {
        breaks: (1..=levels.len()).map(|i| i as f64).collect(),
        labels: levels.clone(),
        levels: Some(levels),
        transform: Transform::Identity,
        range: (lo, hi),
    }
}
