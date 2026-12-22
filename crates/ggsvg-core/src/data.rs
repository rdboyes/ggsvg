use std::io::Read;
use std::path::Path;

use crate::{Error, Result};

#[derive(Debug, Clone, PartialEq)]
pub enum ColumnData {
    /// Missing cells are stored as NaN.
    Numeric(Vec<f64>),
    Text(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Column {
    pub name: String,
    pub data: ColumnData,
}

impl Column {
    pub fn is_numeric(&self) -> bool {
        matches!(self.data, ColumnData::Numeric(_))
    }

    pub fn len(&self) -> usize {
        match &self.data {
            ColumnData::Numeric(v) => v.len(),
            ColumnData::Text(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Cell `i` formatted as text (for previews).
    pub fn cell(&self, i: usize) -> String {
        match &self.data {
            ColumnData::Numeric(v) if v[i].is_nan() => String::new(),
            ColumnData::Numeric(v) => v[i].to_string(),
            ColumnData::Text(v) => v[i].clone(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DataFrame {
    pub columns: Vec<Column>,
}

impl DataFrame {
    pub fn from_csv_path(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_csv_reader(std::fs::File::open(path)?)
    }

    /// Reads a CSV with a header row. A column is numeric when every non-empty cell parses as a number.
    pub fn from_csv_reader<R: Read>(reader: R) -> Result<Self> {
        let mut rdr = csv::ReaderBuilder::new()
            .trim(csv::Trim::All)
            .flexible(true)
            .from_reader(reader);
        let names: Vec<String> = rdr.headers()?.iter().map(str::to_owned).collect();
        let mut cells: Vec<Vec<String>> = vec![Vec::new(); names.len()];
        for record in rdr.records() {
            let record = record?;
            if record.iter().all(str::is_empty) {
                continue;
            }
            for (i, col) in cells.iter_mut().enumerate() {
                col.push(record.get(i).unwrap_or("").to_owned());
            }
        }
        if cells.first().is_none_or(Vec::is_empty) {
            return Err(Error::NoData);
        }
        let columns = names
            .into_iter()
            .zip(cells)
            .enumerate()
            .map(|(i, (name, raw))| {
                let name = if name.is_empty() { format!("column {}", i + 1) } else { name };
                Column { name, data: infer(raw) }
            })
            .collect();
        Ok(Self { columns })
    }

    pub fn nrows(&self) -> usize {
        self.columns.first().map_or(0, Column::len)
    }

    pub fn column(&self, name: &str) -> Result<&Column> {
        self.columns
            .iter()
            .find(|c| c.name == name)
            .ok_or_else(|| Error::MissingColumn(name.to_owned()))
    }

    pub fn numeric(&self, name: &str) -> Result<&[f64]> {
        match &self.column(name)?.data {
            ColumnData::Numeric(v) => Ok(v),
            ColumnData::Text(_) => Err(Error::NotNumeric(name.to_owned())),
        }
    }

    pub fn column_names(&self) -> impl Iterator<Item = &str> {
        self.columns.iter().map(|c| c.name.as_str())
    }

    pub fn numeric_column_names(&self) -> impl Iterator<Item = &str> {
        self.columns.iter().filter(|c| c.is_numeric()).map(|c| c.name.as_str())
    }
}

fn infer(raw: Vec<String>) -> ColumnData {
    let parsed: Option<Vec<f64>> = raw
        .iter()
        .map(|s| if s.is_empty() { Some(f64::NAN) } else { s.parse().ok() })
        .collect();
    match parsed {
        Some(v) if v.iter().any(|x| !x.is_nan()) => ColumnData::Numeric(v),
        _ => ColumnData::Text(raw),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn infers_types_and_missing_values() {
        let csv = "a, b ,c\n1,x,\n2.5,y,3\n,z,4\n";
        let df = DataFrame::from_csv_reader(csv.as_bytes()).unwrap();
        assert_eq!(df.nrows(), 3);
        assert_eq!(df.column_names().collect::<Vec<_>>(), ["a", "b", "c"]);
        let a = df.numeric("a").unwrap();
        assert_eq!(a[..2], [1.0, 2.5]);
        assert!(a[2].is_nan());
        assert!(matches!(df.numeric("b"), Err(Error::NotNumeric(_))));
        assert_eq!(df.numeric_column_names().collect::<Vec<_>>(), ["a", "c"]);
    }

    #[test]
    fn empty_csv_is_an_error() {
        assert!(matches!(DataFrame::from_csv_reader("a,b\n".as_bytes()), Err(Error::NoData)));
    }
}
