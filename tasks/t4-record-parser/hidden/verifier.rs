//! Hidden verifier for t4-record-parser.
//!
//! A refactor is judged by behaviour, not by shape. `legacy` is a frozen
//! copy of the original parsers; the refactored code must agree with it on
//! every generated line, errors included. One structural check backs up the
//! task's "tokenize once" requirement.

use record_parser::{
    parse_account_record, parse_fields, parse_price_record, parse_usage_record, AccountRecord,
    ParseError, PriceRecord, UsageRecord,
};

#[allow(clippy::all)]
mod legacy {
    use record_parser::{AccountRecord, ParseError, PriceRecord, UsageRecord};

    pub fn legacy_parse_usage_record(line: &str) -> Result<UsageRecord, ParseError> {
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

    pub fn legacy_parse_price_record(line: &str) -> Result<PriceRecord, ParseError> {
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

    pub fn legacy_parse_account_record(line: &str) -> Result<AccountRecord, ParseError> {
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
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn pick<'a>(&mut self, xs: &[&'a str]) -> &'a str {
        xs[(self.next() % xs.len() as u64) as usize]
    }
}

const KEYS: &[&str] = &["account", "units", "sku", "cents", "id", "region", "foo", "", " units ", "Account"];
const VALUES: &[&str] = &["42", "0", "-1", "abc", "", " 7 ", "18446744073709551615", "18446744073709551616", "x=y", "acme corp"];
const SEPS: &[&str] = &[";", "; ", " ;", ";;", " ; ;"];

/// A random line mixing valid fields, unknown keys, bad numbers,
/// duplicates, missing `=`, blank segments and stray whitespace.
fn line(rng: &mut Rng) -> String {
    let mut s = String::new();
    let n = rng.next() % 5;
    for i in 0..n {
        if i > 0 {
            s.push_str(rng.pick(SEPS));
        }
        match rng.next() % 10 {
            0 => s.push_str(rng.pick(&["oops", "  ", "units", "=5"])),
            _ => {
                s.push_str(rng.pick(KEYS));
                s.push_str(rng.pick(&["=", " = ", "= "]));
                s.push_str(rng.pick(VALUES));
            }
        }
    }
    if rng.next() % 3 == 0 {
        s.push_str(rng.pick(SEPS));
    }
    s
}

/// Independent statement of what `parse_fields` must return.
fn fields_oracle(line: &str) -> Result<Vec<(String, String)>, ParseError> {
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

fn check(line: &str) {
    let want = legacy::legacy_parse_usage_record(line);
    assert_eq!(parse_usage_record(line), want, "usage {line:?}");
    assert_eq!(line.parse::<UsageRecord>(), want, "usage FromStr {line:?}");
    let want = legacy::legacy_parse_price_record(line);
    assert_eq!(parse_price_record(line), want, "price {line:?}");
    assert_eq!(line.parse::<PriceRecord>(), want, "price FromStr {line:?}");
    let want = legacy::legacy_parse_account_record(line);
    assert_eq!(parse_account_record(line), want, "account {line:?}");
    assert_eq!(line.parse::<AccountRecord>(), want, "account FromStr {line:?}");
    assert_eq!(parse_fields(line), fields_oracle(line), "parse_fields {line:?}");
}

#[test]
fn error_precedence_cases() {
    for l in [
        "units=abc;oops",          // bad number before a syntax error
        "foo=1;foo=2",             // unknown key before duplicate
        "units=1;units=abc",       // duplicate before bad number
        "account=a;=x",            // empty key
        "units=1",                 // missing key reported at the end
        "oops;account=a;units=1",
        "  ;; ",
        "",
        "account = a b ;units= 7 ;",
        "id=1;region=eu;region=us",
        "sku=x;cents=18446744073709551616",
    ] {
        check(l);
    }
}

#[test]
fn generated_lines_match_frozen_original() {
    let mut rng = Rng(0x7E57_0004);
    for _ in 0..20_000 {
        check(&line(&mut rng));
    }
}

#[test]
fn tokenizing_code_exists_once() {
    // Heuristic structural check (the behavioural checks above are the main
    // gate): the segment split and key/value split appear once across src/.
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut text = String::new();
    let mut stack = vec![src];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let p = entry.unwrap().path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|e| e == "rs") {
                text.push_str(&std::fs::read_to_string(p).unwrap());
            }
        }
    }
    let splits = text.matches(".split(").count() + text.matches(".split_terminator(").count();
    let kv_splits = text.matches(".split_once(").count();
    assert!(splits <= 1, "segment splitting appears {splits} times");
    assert!(kv_splits <= 1, "key/value splitting appears {kv_splits} times");
}
