//! Numeric helpers matching R's defaults (quantile type 7, bw.nrd0, qnorm, qt).

pub fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Sample standard deviation (n − 1).
pub fn sd(v: &[f64]) -> f64 {
    if v.len() < 2 {
        return 0.0;
    }
    let m = mean(v);
    (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() - 1) as f64).sqrt()
}

/// Quantile of sorted data, R's type 7.
pub fn quantile_sorted(sorted: &[f64], p: f64) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return f64::NAN;
    }
    let h = (n - 1) as f64 * p;
    let lo = h.floor() as usize;
    let hi = (lo + 1).min(n - 1);
    sorted[lo] + (h - lo as f64) * (sorted[hi] - sorted[lo])
}

pub fn sorted(v: &[f64]) -> Vec<f64> {
    let mut s: Vec<f64> = v.iter().copied().filter(|x| x.is_finite()).collect();
    s.sort_by(f64::total_cmp);
    s
}

/// R's `bw.nrd0`: Silverman's rule of thumb.
pub fn bw_nrd0(v: &[f64]) -> f64 {
    let s = sorted(v);
    if s.len() < 2 {
        return 1.0;
    }
    let hi = sd(&s);
    let iqr = quantile_sorted(&s, 0.75) - quantile_sorted(&s, 0.25);
    let mut lo = hi.min(iqr / 1.34);
    if lo <= 0.0 {
        lo = if hi > 0.0 { hi } else if s[0] != 0.0 { s[0].abs() } else { 1.0 };
    }
    0.9 * lo * (s.len() as f64).powf(-0.2)
}

/// Gaussian kernel density at each of `at`, with bandwidth `bw` and optional weights.
pub fn kde(x: &[f64], w: Option<&[f64]>, bw: f64, at: &[f64]) -> Vec<f64> {
    let total: f64 = w.map_or(x.len() as f64, |w| w.iter().sum());
    let norm = 1.0 / (total * bw * (2.0 * std::f64::consts::PI).sqrt());
    at.iter()
        .map(|&a| {
            x.iter()
                .enumerate()
                .map(|(i, &xi)| {
                    let u = (a - xi) / bw;
                    w.map_or(1.0, |w| w[i]) * (-0.5 * u * u).exp()
                })
                .sum::<f64>()
                * norm
        })
        .collect()
}

pub fn linspace(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    if n < 2 {
        return vec![lo];
    }
    (0..n).map(|i| lo + (hi - lo) * i as f64 / (n - 1) as f64).collect()
}

/// Smallest gap between distinct values (ggplot's `resolution`); 1 if there is none.
pub fn resolution(v: &[f64], zero: bool) -> f64 {
    let mut s = sorted(v);
    if zero {
        s.push(0.0);
        s.sort_by(f64::total_cmp);
    }
    s.dedup();
    let r = s.windows(2).map(|w| w[1] - w[0]).fold(f64::INFINITY, f64::min);
    if r.is_finite() && r > 0.0 { r } else { 1.0 }
}

/// Inverse of the standard normal CDF (Acklam's algorithm, |error| < 1.2e-9).
#[allow(clippy::excessive_precision)]
pub fn qnorm(p: f64) -> f64 {
    const A: [f64; 6] = [-3.969683028665376e1, 2.209460984245205e2, -2.759285104469687e2, 1.383577518672690e2, -3.066479806614716e1, 2.506628277459239];
    const B: [f64; 5] = [-5.447609879822406e1, 1.615858368580409e2, -1.556989798598866e2, 6.680131188771972e1, -1.328068155288572e1];
    const C: [f64; 6] = [-7.784894002430293e-3, -3.223964580411365e-1, -2.400758277161838, -2.549732539343734, 4.374664141464968, 2.938163982698783];
    const D: [f64; 4] = [7.784695709041462e-3, 3.224671290700398e-1, 2.445134137142996, 3.754408661907416];
    if p <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if p >= 1.0 {
        return f64::INFINITY;
    }
    let pl = 0.02425;
    if p < pl {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5]) / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= 1.0 - pl {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        -qnorm(1.0 - p)
    }
}

fn ln_gamma(x: f64) -> f64 {
    // Lanczos approximation (g = 7, n = 9).
    const G: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.5203681218851,
        -1259.1392167224028,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507343278686905,
        -0.13857109526572012,
        9.984_369_578_019_572e-6,
        1.5056327351493116e-7,
    ];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = G[0];
    let t = x + 7.5;
    for (i, g) in G.iter().enumerate().skip(1) {
        a += g / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// Regularized incomplete beta I_x(a, b) (continued fraction, Numerical Recipes).
fn inc_beta(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let bt = (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    let cf = |x: f64, a: f64, b: f64| {
        let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
        let mut c = 1.0;
        let mut d = 1.0 - qab * x / qap;
        d = if d.abs() < 1e-300 { 1e-300 } else { d };
        d = 1.0 / d;
        let mut h = d;
        for m in 1..200 {
            let m = m as f64;
            let m2 = 2.0 * m;
            let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
            d = 1.0 + aa * d;
            d = if d.abs() < 1e-300 { 1e-300 } else { d };
            c = 1.0 + aa / c;
            c = if c.abs() < 1e-300 { 1e-300 } else { c };
            d = 1.0 / d;
            h *= d * c;
            let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
            d = 1.0 + aa * d;
            d = if d.abs() < 1e-300 { 1e-300 } else { d };
            c = 1.0 + aa / c;
            c = if c.abs() < 1e-300 { 1e-300 } else { c };
            d = 1.0 / d;
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() < 3e-14 {
                break;
            }
        }
        h
    };
    if x < (a + 1.0) / (a + b + 2.0) { bt * cf(x, a, b) / a } else { 1.0 - bt * cf(1.0 - x, b, a) / b }
}

/// Student t CDF.
pub fn pt(t: f64, df: f64) -> f64 {
    let x = df / (df + t * t);
    let tail = 0.5 * inc_beta(x, df / 2.0, 0.5);
    if t > 0.0 { 1.0 - tail } else { tail }
}

/// Student t quantile, by bisection on `pt`.
pub fn qt(p: f64, df: f64) -> f64 {
    if df > 1e6 {
        return qnorm(p);
    }
    let (mut lo, mut hi) = (-1e3, 1e3);
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if pt(mid, df) < p {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Deterministic pseudo-random numbers in [0, 1) (xorshift64*), for reproducible jitter.
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    pub fn uniform(&mut self) -> f64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() < tol
    }

    #[test]
    fn matches_r() {
        // quantile(1:10, c(.25,.5,.75)) = 3.25 5.5 7.75
        let v: Vec<f64> = (1..=10).map(f64::from).collect();
        assert!(close(quantile_sorted(&v, 0.25), 3.25, 1e-12));
        assert!(close(quantile_sorted(&v, 0.75), 7.75, 1e-12));
        // bw.nrd0(1:10) = 1.719286
        assert!(close(bw_nrd0(&v), 1.719286, 1e-5), "{}", bw_nrd0(&v));
        // qnorm(0.975) = 1.959964; qt(0.975, 10) = 2.228139
        assert!(close(qnorm(0.975), 1.959964, 1e-6));
        assert!(close(qt(0.975, 10.0), 2.228139, 1e-5), "{}", qt(0.975, 10.0));
        assert!(close(resolution(&[1.0, 2.0, 4.0], false), 1.0, 1e-12));
    }
}
