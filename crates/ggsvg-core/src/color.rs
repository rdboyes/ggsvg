//! Hex color parsing and interpolation.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rgb(pub u8, pub u8, pub u8);

impl Rgb {
    pub fn parse(s: &str) -> Option<Self> {
        let h = s.strip_prefix('#')?;
        let v = |i: usize| u8::from_str_radix(h.get(i..i + 2)?, 16).ok();
        match h.len() {
            6 => Some(Rgb(v(0)?, v(2)?, v(4)?)),
            3 => {
                let d = |i: usize| u8::from_str_radix(h.get(i..i + 1)?, 16).ok().map(|x| x * 17);
                Some(Rgb(d(0)?, d(1)?, d(2)?))
            }
            _ => None,
        }
    }

    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }

    pub fn lerp(self, o: Rgb, t: f64) -> Rgb {
        let f = |a: u8, b: u8| (a as f64 + (b as f64 - a as f64) * t).round() as u8;
        Rgb(f(self.0, o.0), f(self.1, o.1), f(self.2, o.2))
    }
}

/// Samples a multi-stop gradient at `t` in [0, 1]. Stops that fail to parse are skipped.
pub fn sample(stops: &[String], t: f64) -> String {
    let stops: Vec<Rgb> = stops.iter().filter_map(|s| Rgb::parse(s)).collect();
    match stops.len() {
        0 => "#000000".into(),
        1 => stops[0].hex(),
        n => {
            let pos = t.clamp(0.0, 1.0) * (n - 1) as f64;
            let i = (pos.floor() as usize).min(n - 2);
            stops[i].lerp(stops[i + 1], pos - i as f64).hex()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_sample() {
        assert_eq!(Rgb::parse("#fff"), Some(Rgb(255, 255, 255)));
        assert_eq!(Rgb::parse("#102030").unwrap().hex(), "#102030");
        assert_eq!(Rgb::parse("red"), None);
        let g = ["#000000".to_string(), "#ffffff".to_string()];
        assert_eq!(sample(&g, 0.5), "#808080");
        assert_eq!(sample(&g, 2.0), "#ffffff");
    }
}
