//! WRONG on purpose: tokenizes the whole line before interpreting it, which changes which error wins when a line has several problems.
//!
//! Parsers for `key=value; key=value` records from a billing export.
//!
//! One tokenizer (`fields`) is shared by every record type. It is lazy on
//! purpose: records consume it segment by segment, so an error in an early
//! segment (for example a bad number) is still reported before a syntax
//! error in a later one, exactly as the original copy-pasted parsers did.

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

/// Lazy tokenizer over `key=value` segments separated by `;`.
pub struct Fields<'a> {
    segments: std::str::Split<'a, char>,
    seen: Vec<&'a str>,
    failed: bool,
}

/// Iterate the trimmed `(key, value)` pairs of `line`, left to right.
/// Empty segments are skipped. Stops after the first error.
pub fn fields(line: &str) -> Fields<'_> {
    Fields {
        segments: line.split(';'),
        seen: Vec::new(),
        failed: false,
    }
}

impl<'a> Iterator for Fields<'a> {
    type Item = Result<(&'a str, &'a str), ParseError>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.failed {
            return None;
        }
        let result = loop {
            let seg = self.segments.next()?.trim();
            if seg.is_empty() {
                continue;
            }
            let Some((k, v)) = seg.split_once('=') else {
                break Err(ParseError::MissingEquals);
            };
            let (k, v) = (k.trim(), v.trim());
            if k.is_empty() {
                break Err(ParseError::EmptyKey);
            }
            if self.seen.contains(&k) {
                break Err(ParseError::DuplicateKey(k.to_string()));
            }
            self.seen.push(k);
            break Ok((k, v));
        };
        self.failed = result.is_err();
        Some(result)
    }
}

/// Eager form of [`fields`], with owned strings.
pub fn parse_fields(line: &str) -> Result<Vec<(String, String)>, ParseError> {
    fields(line)
        .map(|f| f.map(|(k, v)| (k.to_string(), v.to_string())))
        .collect()
}

fn number(key: &str, value: &str) -> Result<u64, ParseError> {
    value.parse().map_err(|_| ParseError::InvalidNumber(key.to_string()))
}

fn required<T>(slot: Option<T>, key: &str) -> Result<T, ParseError> {
    slot.ok_or_else(|| ParseError::MissingKey(key.to_string()))
}

fn unknown<T>(key: &str) -> Result<T, ParseError> {
    Err(ParseError::UnknownKey(key.to_string()))
}

impl FromStr for UsageRecord {
    type Err = ParseError;

    fn from_str(line: &str) -> Result<Self, ParseError> {
        let (mut account, mut units) = (None, None);
        for (k, v) in parse_fields(line)? {
            match (k.as_str(), v.as_str()) {
                ("account", v) => account = Some(v.to_string()),
                ("units", v) => units = Some(number("units", v)?),
                (k, _) => return unknown(k),
            }
        }
        Ok(UsageRecord {
            account: required(account, "account")?,
            units: required(units, "units")?,
        })
    }
}

impl FromStr for PriceRecord {
    type Err = ParseError;

    fn from_str(line: &str) -> Result<Self, ParseError> {
        let (mut sku, mut cents) = (None, None);
        for (k, v) in parse_fields(line)? {
            match (k.as_str(), v.as_str()) {
                ("sku", v) => sku = Some(v.to_string()),
                ("cents", v) => cents = Some(number("cents", v)?),
                (k, _) => return unknown(k),
            }
        }
        Ok(PriceRecord {
            sku: required(sku, "sku")?,
            cents: required(cents, "cents")?,
        })
    }
}

impl FromStr for AccountRecord {
    type Err = ParseError;

    fn from_str(line: &str) -> Result<Self, ParseError> {
        let (mut id, mut region) = (None, None);
        for (k, v) in parse_fields(line)? {
            match (k.as_str(), v.as_str()) {
                ("id", v) => id = Some(v.to_string()),
                ("region", v) => region = Some(v.to_string()),
                (k, _) => return unknown(k),
            }
        }
        Ok(AccountRecord {
            id: required(id, "id")?,
            region: required(region, "region")?,
        })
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
