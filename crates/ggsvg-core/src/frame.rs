//! The per-layer data the build pipeline passes between steps (like a ggplot layer data frame).

use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Vals {
    Num(Vec<f64>),
    Cat(Vec<String>),
    /// A list of numbers per row (boxplot outliers).
    List(Vec<Vec<f64>>),
}

impl Vals {
    pub fn len(&self) -> usize {
        match self {
            Vals::Num(v) => v.len(),
            Vals::Cat(v) => v.len(),
            Vals::List(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    fn take(&self, idx: &[usize]) -> Vals {
        match self {
            Vals::Num(v) => Vals::Num(idx.iter().map(|&i| v[i]).collect()),
            Vals::Cat(v) => Vals::Cat(idx.iter().map(|&i| v[i].clone()).collect()),
            Vals::List(v) => Vals::List(idx.iter().map(|&i| v[i].clone()).collect()),
        }
    }

    /// Cell `i` as text (numbers formatted compactly).
    pub fn text(&self, i: usize) -> String {
        match self {
            Vals::Num(v) => crate::scale::format_number(v[i]),
            Vals::Cat(v) => v[i].clone(),
            Vals::List(_) => String::new(),
        }
    }
}

/// Rows of a layer: named columns plus the group and facet panel of each row.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Frame {
    pub n: usize,
    pub group: Vec<usize>,
    pub panel: Vec<usize>,
    pub cols: BTreeMap<&'static str, Vals>,
}

impl Frame {
    pub fn new(n: usize) -> Self {
        Self { n, group: vec![0; n], panel: vec![0; n], cols: BTreeMap::new() }
    }

    pub fn num(&self, name: &str) -> Option<&[f64]> {
        match self.cols.get(name) {
            Some(Vals::Num(v)) => Some(v),
            _ => None,
        }
    }

    pub fn num_mut(&mut self, name: &str) -> Option<&mut Vec<f64>> {
        match self.cols.get_mut(name) {
            Some(Vals::Num(v)) => Some(v),
            _ => None,
        }
    }

    pub fn cat(&self, name: &str) -> Option<&[String]> {
        match self.cols.get(name) {
            Some(Vals::Cat(v)) => Some(v),
            _ => None,
        }
    }

    pub fn list(&self, name: &str) -> Option<&[Vec<f64>]> {
        match self.cols.get(name) {
            Some(Vals::List(v)) => Some(v),
            _ => None,
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.cols.contains_key(name)
    }

    pub fn set(&mut self, name: &'static str, v: Vals) {
        debug_assert_eq!(v.len(), self.n, "column {name}");
        self.cols.insert(name, v);
    }

    pub fn set_num(&mut self, name: &'static str, v: Vec<f64>) {
        self.set(name, Vals::Num(v));
    }

    /// Value of numeric column `name` at row `i`, if present.
    pub fn get(&self, name: &str, i: usize) -> Option<f64> {
        self.num(name).map(|v| v[i])
    }

    /// The rows at `idx`, in that order.
    pub fn take(&self, idx: &[usize]) -> Frame {
        Frame {
            n: idx.len(),
            group: idx.iter().map(|&i| self.group[i]).collect(),
            panel: idx.iter().map(|&i| self.panel[i]).collect(),
            cols: self.cols.iter().map(|(k, v)| (*k, v.take(idx))).collect(),
        }
    }

    /// Row indices split by (panel, group), in sorted order.
    pub fn split(&self) -> Vec<((usize, usize), Vec<usize>)> {
        let mut map: BTreeMap<(usize, usize), Vec<usize>> = BTreeMap::new();
        for i in 0..self.n {
            map.entry((self.panel[i], self.group[i])).or_default().push(i);
        }
        map.into_iter().collect()
    }

    /// Row indices split by panel.
    pub fn split_panels(&self) -> Vec<(usize, Vec<usize>)> {
        let mut map: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (i, &p) in self.panel.iter().enumerate() {
            map.entry(p).or_default().push(i);
        }
        map.into_iter().collect()
    }

    /// Appends `other`'s rows. Columns missing on either side are filled (NaN / "" / empty list).
    pub fn append(&mut self, other: Frame) {
        let keys: Vec<&'static str> = self.cols.keys().chain(other.cols.keys()).copied().collect();
        for k in keys {
            if !self.cols.contains_key(k) {
                let filler = match &other.cols[k] {
                    Vals::Num(_) => Vals::Num(vec![f64::NAN; self.n]),
                    Vals::Cat(_) => Vals::Cat(vec![String::new(); self.n]),
                    Vals::List(_) => Vals::List(vec![Vec::new(); self.n]),
                };
                self.cols.insert(k, filler);
            }
        }
        for (k, v) in self.cols.iter_mut() {
            match (v, other.cols.get(k)) {
                (Vals::Num(a), Some(Vals::Num(b))) => a.extend(b),
                (Vals::Cat(a), Some(Vals::Cat(b))) => a.extend(b.iter().cloned()),
                (Vals::List(a), Some(Vals::List(b))) => a.extend(b.iter().cloned()),
                (Vals::Num(a), _) => a.extend(std::iter::repeat_n(f64::NAN, other.n)),
                (Vals::Cat(a), _) => a.extend(std::iter::repeat_n(String::new(), other.n)),
                (Vals::List(a), _) => a.extend(std::iter::repeat_n(Vec::new(), other.n)),
            }
        }
        self.group.extend(other.group);
        self.panel.extend(other.panel);
        self.n += other.n;
    }

    /// For stat output: copy columns that are constant within the group (e.g. color, fill)
    /// from the input rows onto `n` output rows, as ggplot does.
    pub fn carry_constants(&mut self, input: &Frame, rows: &[usize], skip: &[&str]) {
        for (k, v) in &input.cols {
            if self.cols.contains_key(k) || skip.contains(k) {
                continue;
            }
            let constant = match v {
                Vals::Num(x) => rows.windows(2).all(|w| x[w[0]].to_bits() == x[w[1]].to_bits()),
                Vals::Cat(x) => rows.windows(2).all(|w| x[w[0]] == x[w[1]]),
                Vals::List(_) => false,
            };
            if constant && let Some(&first) = rows.first() {
                let filled = match v {
                    Vals::Num(x) => Vals::Num(vec![x[first]; self.n]),
                    Vals::Cat(x) => Vals::Cat(vec![x[first].clone(); self.n]),
                    Vals::List(_) => unreachable!(),
                };
                self.cols.insert(k, filled);
            }
        }
    }
}
