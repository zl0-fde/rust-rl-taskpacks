//! Another valid refactor: one table-driven record reader. Each record type
//! lists its keys and how to check each value; the reader walks the line
//! once, left to right, so error precedence matches the original code.

use std::str::FromStr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// A non-empty segment without `=`.
    MissingEquals,
    /// `=value` with nothing (after trimming) before `=`.
    EmptyKey,
    DuplicateKey(String),
    UnknownKey(String),
    MissingKey(String),
    InvalidNumber(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageRecord {
    pub account: String,
    pub units: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriceRecord {
    pub sku: String,
    pub cents: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountRecord {
    pub id: String,
    pub region: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Text,
    Number,
}

/// Walk the segments of `line`, calling `on_field` for each `(key, value)`.
/// `on_field` may stop the walk with an error.
fn walk<'a>(
    line: &'a str,
    mut on_field: impl FnMut(&'a str, &'a str) -> Result<(), ParseError>,
) -> Result<(), ParseError> {
    let mut seen: Vec<&str> = Vec::new();
    for seg in line.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let (k, v) = seg.split_once('=').ok_or(ParseError::MissingEquals)?;
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() {
            return Err(ParseError::EmptyKey);
        }
        if seen.contains(&k) {
            return Err(ParseError::DuplicateKey(k.to_string()));
        }
        seen.push(k);
        on_field(k, v)?;
    }
    Ok(())
}

pub fn parse_fields(line: &str) -> Result<Vec<(String, String)>, ParseError> {
    let mut out = Vec::new();
    walk(line, |k, v| {
        out.push((k.to_string(), v.to_string()));
        Ok(())
    })?;
    Ok(out)
}

/// Read the values of `schema`'s keys, in schema order.
fn read<const N: usize>(line: &str, schema: [(&str, Kind); N]) -> Result<[String; N], ParseError> {
    let mut values: [Option<String>; N] = std::array::from_fn(|_| None);
    walk(line, |k, v| {
        let i = schema
            .iter()
            .position(|(name, _)| *name == k)
            .ok_or_else(|| ParseError::UnknownKey(k.to_string()))?;
        if schema[i].1 == Kind::Number && v.parse::<u64>().is_err() {
            return Err(ParseError::InvalidNumber(k.to_string()));
        }
        values[i] = Some(v.to_string());
        Ok(())
    })?;
    let mut out: [String; N] = std::array::from_fn(|_| String::new());
    for (i, slot) in values.into_iter().enumerate() {
        out[i] = slot.ok_or_else(|| ParseError::MissingKey(schema[i].0.to_string()))?;
    }
    Ok(out)
}

fn num(s: &str) -> u64 {
    s.parse().expect("validated by read()")
}

impl FromStr for UsageRecord {
    type Err = ParseError;
    fn from_str(line: &str) -> Result<Self, ParseError> {
        let [account, units] = read(line, [("account", Kind::Text), ("units", Kind::Number)])?;
        Ok(UsageRecord { account, units: num(&units) })
    }
}

impl FromStr for PriceRecord {
    type Err = ParseError;
    fn from_str(line: &str) -> Result<Self, ParseError> {
        let [sku, cents] = read(line, [("sku", Kind::Text), ("cents", Kind::Number)])?;
        Ok(PriceRecord { sku, cents: num(&cents) })
    }
}

impl FromStr for AccountRecord {
    type Err = ParseError;
    fn from_str(line: &str) -> Result<Self, ParseError> {
        let [id, region] = read(line, [("id", Kind::Text), ("region", Kind::Text)])?;
        Ok(AccountRecord { id, region })
    }
}

pub fn parse_usage_record(line: &str) -> Result<UsageRecord, ParseError> {
    line.parse()
}

pub fn parse_price_record(line: &str) -> Result<PriceRecord, ParseError> {
    line.parse()
}

pub fn parse_account_record(line: &str) -> Result<AccountRecord, ParseError> {
    line.parse()
}
