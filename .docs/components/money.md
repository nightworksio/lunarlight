---
goal: Work with money
---

# Bank statements and identifiers

The numbers a business is handed by banks, governments and shops, read
and checked before anything trusts them.

| Component | What it is for | Rust | PHP | TypeScript |
|---|---|---|---|---|
| [`statement`](#statement) | CAMT.053, MT940, CODA and bank CSVs read into one model | yes | yes | yes, and in wasm |
| [`ident`](#ident) | IBAN, VAT, postcode, phone, GTIN and more, checked and written one way | yes | yes | yes |

## `statement`

Every format says the same things in different shapes: an account, its
opening and closing balances, and entries. They are read into one model,
with amounts in minor units and a check that the entries add up to the
balances.

<!-- from: crates/lunarlight-statement/src/lib.rs -->

```rust
// MT940 writes a date without its century, so the reader is told the year.
let (format, statements) = read(file.as_bytes(), &Options::in_year(2026))?;
assert_eq!(format, Format::Mt940);

// The pages of one statement are read as the one statement.
assert_eq!(statements.len(), 1);
let statement = &statements[0];
assert_eq!(statement.entries.len(), 2);
let entry = &statement.entries[0];
assert_eq!(entry.amount.minor(), -1_000);
assert_eq!(entry.amount.currency().to_string(), "EUR");
assert_eq!(entry.direction, Direction::Debit);
assert_eq!(entry.remittance.as_deref(), Some("Eerste blad"));
assert_eq!(statement.check(), Ok(Verdict::Balanced));
```

In PHP a statement's check says what is off, and `toArray` is its JSON:

<!-- from: bindings/php/tests/StatementAnswersTest.php -->

```php
[$statement] = self::read('unbalanced.mt940');

self::assertSame(
    ['unbalanced' => ['difference' => ['minor' => -100, 'currency' => 'EUR']]],
    $statement->check(),
);
```

In TypeScript the package reads every format itself, in a Worker as in
Node. `useWasm` hands it the WebAssembly module, which answers the same
and sooner. Without it:

<!-- from: packages/ts/statement/test/read.test.ts -->

```ts
const file = new TextEncoder().encode(':20:1\n:25:NL00BANK0123456789\n:28C:1\n');
expect(detect(file)).toBe('mt940');
expect(detect(new Uint8Array([1]))).toBeNull();
expect(read(file, { year: 2026 }).format).toBe('mt940');
```

A file past its `Limits` is refused, and an error says its kind and
where, never what the file holds. See the
[crate README](../../crates/lunarlight-statement/README.md),
[the spec](../spec/l2.md) and [`vectors/statement`](../../vectors/statement).

## `ident`

Each identifier is read as people write it, checked by its own rule
(a check digit, a length per country), and written one way:

<!-- from: crates/lunarlight-ident/src/lib.rs -->

```rust
use lunarlight_ident::{Country, Dialling, Gtin, Iban, Kind, Phone, Postcode, Restricted, Vat};

assert_eq!(Iban::read("nl91 abna 0417 1643 00").unwrap().as_str(), "NL91ABNA0417164300");
assert_eq!(Vat::read("GR 094 259 216").unwrap().as_str(), "EL094259216");
assert_eq!(Vat::read_in(Country::Netherlands, "000099998B57").unwrap().as_str(), "NL000099998B57");
assert_eq!(Postcode::read("2601dc").unwrap().as_str(), "2601 DC");
assert_eq!(Gtin::read("2012345678903").unwrap().restricted(), Some(Restricted::Region));

let dutch = Dialling::new(31).unwrap();
assert_eq!(Phone::read_in("+31 (0)6 1234 5678", &dutch).unwrap().as_str(), "+31612345678");
assert_eq!(Phone::read_in("06-12345678", &dutch).unwrap().as_str(), "+31612345678");
assert_eq!(Phone::read("06-12345678").unwrap_err().reason(), Kind::National);
```

<!-- from: bindings/php/tests/IdentAnswersTest.php -->

```php
$iban = Iban::read('nl91 abna 0417 1643 00');

self::assertSame(
    ['NL91ABNA0417164300', 'NL', 'ABNA0417164300', 'NL91 ABNA 0417 1643 00', 'NL91ABNA0417164300'],
    [$iban->text, $iban->country, $iban->bban, $iban->printed(), (string) $iban],
);
```

A refusal says its `Kind` and never the text it was given. See the
[crate README](../../crates/lunarlight-ident/README.md),
[the spec](../spec/l1-names.md) and [`vectors/ident`](../../vectors/ident).
