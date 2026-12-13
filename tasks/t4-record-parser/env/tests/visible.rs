// Fails to compile until the refactor adds `parse_fields` and `FromStr`.
use record_parser::{parse_fields, parse_usage_record, ParseError, UsageRecord};

#[test]
fn new_api_matches_old() {
    let line = " account = acme ; units=42 ;";
    let rec: UsageRecord = line.parse().unwrap();
    assert_eq!(rec, parse_usage_record(line).unwrap());
    assert_eq!(
        parse_fields(line).unwrap(),
        vec![("account".to_string(), "acme".to_string()), ("units".to_string(), "42".to_string())]
    );
    assert_eq!(parse_fields("a=1;a=2"), Err(ParseError::DuplicateKey("a".into())));
}
