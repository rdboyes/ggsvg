//! stat_smooth: linear regression or loess, with a confidence band.

use super::StatCtx;
use super::math::*;
use crate::frame::Frame;
use crate::spec::SmoothMethod;

const N_EVAL: usize = 80;

pub fn smooth(data: &Frame, rows: &[usize], ctx: &StatCtx) -> Frame {
    let (Some(x), Some(y)) = (data.num("x"), data.num("y")) else { return Frame::new(0) };
    let pts: Vec<(f64, f64)> = rows.iter().map(|&i| (x[i], y[i])).filter(|(a, b)| a.is_finite() && b.is_finite()).collect();
    let mut ux: Vec<f64> = pts.iter().map(|p| p.0).collect();
    ux.sort_by(f64::total_cmp);
    ux.dedup();
    if ux.len() < 2 {
        return Frame::new(0);
    }
    let method = ctx.params.method.unwrap_or(if pts.len() < 1000 { SmoothMethod::Loess } else { SmoothMethod::Lm });
    let at = linspace(ux[0], ux[ux.len() - 1], N_EVAL);
    let (xs, ys): (Vec<f64>, Vec<f64>) = pts.into_iter().unzip();
    let fit = match method {
        SmoothMethod::Loess if ux.len() >= 4 => loess(&xs, &ys, &at, ctx.params.span),
        _ => lm(&xs, &ys, &at),
    };
    let Some((yhat, se, df)) = fit else { return Frame::new(0) };
    let t = qt(0.5 + ctx.params.level / 2.0, df.max(1.0));
    let n = at.len();
    let mut f = Frame::new(n);
    if ctx.params.se {
        f.set_num("ymin", (0..n).map(|i| yhat[i] - t * se[i]).collect());
        f.set_num("ymax", (0..n).map(|i| yhat[i] + t * se[i]).collect());
    }
    f.set_num("se", se);
    f.set_num("y", yhat);
    f.set_num("x", at);
    f
}

/// Ordinary least squares y = a + bx. Returns fitted values and standard errors at `at`, and residual df.
fn lm(x: &[f64], y: &[f64], at: &[f64]) -> Option<(Vec<f64>, Vec<f64>, f64)> {
    let n = x.len() as f64;
    let (mx, my) = (mean(x), mean(y));
    let sxx: f64 = x.iter().map(|v| (v - mx).powi(2)).sum();
    if sxx <= 0.0 {
        return None;
    }
    let b = x.iter().zip(y).map(|(a, c)| (a - mx) * (c - my)).sum::<f64>() / sxx;
    let a = my - b * mx;
    let df = n - 2.0;
    let rss: f64 = x.iter().zip(y).map(|(xi, yi)| (yi - a - b * xi).powi(2)).sum();
    let s = if df > 0.0 { (rss / df).sqrt() } else { 0.0 };
    let yhat = at.iter().map(|v| a + b * v).collect();
    let se = at.iter().map(|v| s * (1.0 / n + (v - mx).powi(2) / sxx).sqrt()).collect();
    Some((yhat, se, df))
}

/// Weights l(x0) such that the local quadratic fit at x0 is l · y (tricube weights over the
/// nearest `span` fraction of points). Falls back to a local line if the quadratic is singular.
fn loess_weights(x: &[f64], x0: f64, span: f64) -> Option<Vec<f64>> {
    let n = x.len();
    let q = ((span * n as f64).floor() as usize).clamp(3, n);
    let mut d: Vec<f64> = x.iter().map(|v| (v - x0).abs()).collect();
    let mut ds = d.clone();
    ds.sort_by(f64::total_cmp);
    let mut dmax = ds[q - 1];
    if span > 1.0 {
        dmax *= span;
    }
    if dmax <= 0.0 {
        dmax = f64::MIN_POSITIVE;
    }
    let w: Vec<f64> = d.iter_mut().map(|v| {
        let u = (*v / dmax).min(1.0);
        (1.0 - u.powi(3)).powi(3)
    }).collect();
    for degree in [2usize, 1] {
        let k = degree + 1;
        // Normal equations (XᵀWX) β = XᵀW y, X = [1, (x−x0), (x−x0)²].
        let mut m = vec![vec![0.0; k]; k];
        for i in 0..n {
            let t = x[i] - x0;
            let basis = [1.0, t, t * t];
            for r in 0..k {
                for c in 0..k {
                    m[r][c] += w[i] * basis[r] * basis[c];
                }
            }
        }
        // First row of (XᵀWX)⁻¹, by solving M z = e1.
        let Some(z) = solve(m, {
            let mut e = vec![0.0; k];
            e[0] = 1.0;
            e
        }) else {
            continue;
        };
        let l = (0..n)
            .map(|i| {
                let t = x[i] - x0;
                let basis = [1.0, t, t * t];
                w[i] * (0..k).map(|r| z[r] * basis[r]).sum::<f64>()
            })
            .collect();
        return Some(l);
    }
    None
}

fn loess(x: &[f64], y: &[f64], at: &[f64], span: f64) -> Option<(Vec<f64>, Vec<f64>, f64)> {
    let n = x.len();
    // Residual scale from the smoother at the data points; enp = trace of the smoother matrix.
    let mut rss = 0.0;
    let mut enp = 0.0;
    for i in 0..n {
        let l = loess_weights(x, x[i], span)?;
        let fit: f64 = l.iter().zip(y).map(|(a, b)| a * b).sum();
        rss += (y[i] - fit).powi(2);
        enp += l[i];
    }
    let df = (n as f64 - enp).max(1.0);
    let s = (rss / df).sqrt();
    let mut yhat = Vec::with_capacity(at.len());
    let mut se = Vec::with_capacity(at.len());
    for &a in at {
        let l = loess_weights(x, a, span)?;
        yhat.push(l.iter().zip(y).map(|(p, q)| p * q).sum());
        se.push(s * l.iter().map(|v| v * v).sum::<f64>().sqrt());
    }
    Some((yhat, se, df))
}

/// Gaussian elimination with partial pivoting.
fn solve(mut m: Vec<Vec<f64>>, mut b: Vec<f64>) -> Option<Vec<f64>> {
    let k = b.len();
    let scale = m.iter().flatten().fold(0.0f64, |a, v| a.max(v.abs())).max(1e-300);
    for col in 0..k {
        let piv = (col..k).max_by(|&a, &c| m[a][col].abs().total_cmp(&m[c][col].abs()))?;
        if m[piv][col].abs() < 1e-12 * scale {
            return None;
        }
        m.swap(col, piv);
        b.swap(col, piv);
        for r in col + 1..k {
            let f = m[r][col] / m[col][col];
            for c in col..k {
                m[r][c] -= f * m[col][c];
            }
            b[r] -= f * b[col];
        }
    }
    let mut z = vec![0.0; k];
    for r in (0..k).rev() {
        z[r] = (b[r] - (r + 1..k).map(|c| m[r][c] * z[c]).sum::<f64>()) / m[r][r];
    }
    Some(z)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lm_matches_r() {
        // lm(y ~ x) for x = 1..5, y = c(2.1, 3.9, 6.2, 7.8, 10.1): a = 0.05, b = 1.99
        let x = [1.0, 2.0, 3.0, 4.0, 5.0];
        let y = [2.1, 3.9, 6.2, 7.8, 10.1];
        let (yhat, _, df) = lm(&x, &y, &[0.0, 1.0]).unwrap();
        assert!((yhat[0] - 0.05).abs() < 1e-9 && (yhat[1] - 2.04).abs() < 1e-9, "{yhat:?}");
        assert_eq!(df, 3.0);
    }

    #[test]
    fn loess_reproduces_a_quadratic() {
        let x: Vec<f64> = (0..30).map(|i| i as f64 / 3.0).collect();
        let y: Vec<f64> = x.iter().map(|v| 1.0 + 0.5 * v - 0.2 * v * v).collect();
        let (yhat, _, _) = loess(&x, &y, &[2.0, 5.0], 0.75).unwrap();
        assert!((yhat[0] - (1.0 + 1.0 - 0.8)).abs() < 1e-6, "{yhat:?}");
    }
}
