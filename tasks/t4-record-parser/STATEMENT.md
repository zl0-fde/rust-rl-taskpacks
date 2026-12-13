# Refactor the record parsers

`src/lib.rs` has three parsers (`parse_usage_record`, `parse_price_record`,
`parse_account_record`) that repeat the same tokenizing code. A fourth record
type is coming, and nobody wants a fourth copy.

Refactor so that:

1. There is one shared tokenizer:
   `pub fn parse_fields(line: &str) -> Result<Vec<(String, String)>, ParseError>`
   It returns the trimmed `(key, value)` pairs in order, skips empty
   segments, and reports `MissingEquals`, `EmptyKey` and `DuplicateKey` the
   same way the current code does. It knows nothing about record types.
2. `UsageRecord`, `PriceRecord` and `AccountRecord` implement
   `std::str::FromStr` with `type Err = ParseError`.
3. The three `parse_*_record` functions stay public and keep working (they
   may become one-line wrappers).
4. The split/trim tokenizing code exists **once** in `src/lib.rs`.

**Behaviour must not change.** For every input line, every parser must
return exactly what the current code returns, including *which* error is
reported when a line has several problems. The current code reports the
problem in the first offending segment, reading left to right, and checks
for missing keys only at the end.

Keep `ParseError` and the record structs as they are. Hidden tests compare
your code with a frozen copy of the current parsers on many generated lines.
