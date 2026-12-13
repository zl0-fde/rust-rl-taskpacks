//! WRONG on purpose: adds the new API as wrappers but keeps all three
//! copies of the tokenizer, so nothing was actually refactored.
//!
//! Parsers for `key=value; key=value` records from a billing export.
//!
//! The three parsers below were written one after another and share most of
//! their logic by copy and paste.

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

pub fn parse_usage_record(line: &str) -> Result<UsageRecord, ParseError> {
    let mut account: Option<String> = None;
    let mut units: Option<u64> = None;
    for seg in line.split(';') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        let (k, v) = seg.split_once('=').ok_or(ParseError::MissingEquals)?;
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() {
            return Err(ParseError::EmptyKey);
        }
        match k {
            "account" => {
                if account.is_some() {
                    return Err(ParseError::DuplicateKey(k.to_string()));
                }
                account = Some(v.to_string());
            }
            "units" => {
                if units.is_some() {
                    return Err(ParseError::DuplicateKey(k.to_string()));
                }
                units = Some(v.parse().map_err(|_| ParseError::InvalidNumber(k.to_string()))?);
            }
            other => return Err(ParseError::UnknownKey(other.to_string())),
        }
    }
    Ok(UsageRecord {
        account: account.ok_or_else(|| ParseError::MissingKey("account".into()))?,
        units: units.ok_or_else(|| ParseError::MissingKey("units".into()))?,
    })
}

pub fn parse_price_record(line: &str) -> Result<PriceRecord, ParseError> {
    let mut sku: Option<String> = None;
    let mut cents: Option<u64> = None;
    for seg in line.split(';') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        let (k, v) = seg.split_once('=').ok_or(ParseError::MissingEquals)?;
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() {
            return Err(ParseError::EmptyKey);
        }
        match k {
            "sku" => {
                if sku.is_some() {
                    return Err(ParseError::DuplicateKey(k.to_string()));
                }
                sku = Some(v.to_string());
            }
            "cents" => {
                if cents.is_some() {
                    return Err(ParseError::DuplicateKey(k.to_string()));
                }
                cents = Some(v.parse().map_err(|_| ParseError::InvalidNumber(k.to_string()))?);
            }
            other => return Err(ParseError::UnknownKey(other.to_string())),
        }
    }
    Ok(PriceRecord {
        sku: sku.ok_or_else(|| ParseError::MissingKey("sku".into()))?,
        cents: cents.ok_or_else(|| ParseError::MissingKey("cents".into()))?,
    })
}

pub fn parse_account_record(line: &str) -> Result<AccountRecord, ParseError> {
    let mut id: Option<String> = None;
    let mut region: Option<String> = None;
    for seg in line.split(';') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        let (k, v) = seg.split_once('=').ok_or(ParseError::MissingEquals)?;
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() {
            return Err(ParseError::EmptyKey);
        }
        match k {
            "id" => {
                if id.is_some() {
                    return Err(ParseError::DuplicateKey(k.to_string()));
                }
                id = Some(v.to_string());
            }
            "region" => {
                if region.is_some() {
                    return Err(ParseError::DuplicateKey(k.to_string()));
                }
                region = Some(v.to_string());
            }
            other => return Err(ParseError::UnknownKey(other.to_string())),
        }
    }
    Ok(AccountRecord {
        id: id.ok_or_else(|| ParseError::MissingKey("id".into()))?,
        region: region.ok_or_else(|| ParseError::MissingKey("region".into()))?,
    })
}

pub fn parse_fields(line: &str) -> Result<Vec<(String, String)>, ParseError> {
    let mut out: Vec<(String, String)> = Vec::new();
    for seg in line.split(';') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        let (k, v) = seg.split_once('=').ok_or(ParseError::MissingEquals)?;
        let (k, v) = (k.trim(), v.trim());
        if k.is_empty() {
            return Err(ParseError::EmptyKey);
        }
        if out.iter().any(|(seen, _)| seen == k) {
            return Err(ParseError::DuplicateKey(k.to_string()));
        }
        out.push((k.to_string(), v.to_string()));
    }
    Ok(out)
}

impl std::str::FromStr for UsageRecord {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<Self, ParseError> {
        parse_usage_record(s)
    }
}

impl std::str::FromStr for PriceRecord {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<Self, ParseError> {
        parse_price_record(s)
    }
}

impl std::str::FromStr for AccountRecord {
    type Err = ParseError;
    fn from_str(s: &str) -> Result<Self, ParseError> {
        parse_account_record(s)
    }
}
