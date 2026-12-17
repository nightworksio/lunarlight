# Statement vectors

What `input` and `expect` hold for `lunarlight-statement`. The format around
them is in [`vectors/README.md`](../README.md).

Every file here is written by hand for its case. No account, name, reference
or amount in them is anyone's: the Dutch accounts carry the bank identifier
`LUNA` and the Belgian ones the bank code `999`, which the registries of
Betaalvereniging Nederland and of the National Bank of Belgium list for no
bank.

## The input

| Key | What it holds |
|-----|---------------|
| `op` | What is asked: `detect`, `read` or `check` about the file, or `options` about the options alone. |
| `file` | The file to read, relative to the vector's own directory. `options` takes none. Its bytes are the input as they are, line endings, byte order mark and encoding included. A runner reads them as bytes and never as text. |
| `format` | The format to read the file as: `camt052`, `camt053`, `camt054`, `mt940`, `coda`, `paypal-csv`, `asn-csv`, `ing-nl-csv`, `n26-csv` or `revolut-csv`. `detect` takes none. A `read` or a `check` may leave it out or give `null`, and the file is then read as the format it is detected to be. |
| `year` | The year the file is read in, which settles a two-digit year. `detect` takes none. An `options` case may give one a reader does not read in. |
| `limits` | May be left out. It names only the limits a case lowers, of `bytes`, `line`, `lines`, `field`, `entries` and `depth`, and every other limit keeps its default. An `options` case may name one there is not, or give one a value that is no whole number of zero or more. |

One file may be the input of several vectors, and every file that is not a
`.json` or this page is the input of at least one. A runner fails on a file
no vector reads.

## The answer

### `detect`

`{ "ok": "<format>" }`, with a name from the list above, or `{ "ok": null }`
for a file of no format.

### `read`

`{ "ok": [ statement, … ] }`, every statement of the file in the order of the
file, or `{ "error": "<kind>" }` with the name of the refusal in `snake_case`.
Only the kind is compared: the line or the limit an error carries is not part
of a vector.

A statement is written with every key present, and `null` where the file
states nothing:

```json
{
  "account": { "number": "NL45LUNA0000000001", "currency": "EUR" },
  "id": "STMT20260430",
  "sequence": "4/1",
  "period": { "from": "2026-04-01", "to": "2026-04-30" },
  "opening": { "amount": { "minor": 100000, "currency": "EUR" }, "date": "2026-04-01" },
  "closing": { "amount": { "minor": 310000, "currency": "EUR" }, "date": "2026-04-30" },
  "entries": [
    {
      "booked": "2026-04-02",
      "value_date": "2026-04-02",
      "amount": { "minor": -1250, "currency": "EUR" },
      "direction": "debit",
      "settled": null,
      "counterparty": { "name": "Tuinvereniging De Spade", "account": "NL18LUNA0000000002", "bic": null },
      "remittance": "Contributie april",
      "end_to_end_id": "E2E-2026-0001",
      "bank_reference": "B260402000000001",
      "kind": "NDDT",
      "raw": { "mandate_id": "MANDAAT-0042" }
    }
  ],
  "remarks": [ { "not_booked": { "count": 2 } } ]
}
```

- An amount is whole minor units of its currency, signed: money out is
  negative. `direction` is `credit` or `debit` and is stated apart, because an
  amount of zero has no sign.
- A day is `YYYY-MM-DD`.
- `raw` is an object of strings, and a runner compares it without regard to
  the order of its keys. A key is only there when the file states a value for
  it.
- A remark is `"closing_unreadable"`, `{ "not_booked": { "count" } }`,
  `{ "orphaned": { "count" } }`, `{ "unsettled": { "lines" } }` or
  `{ "unreadable": { "lines" } }`. Where a statement has several they stand in
  the order of this list, and a runner compares them in order. `lines` is a
  list of line numbers counted from one, in the order of the file.

### `check`

`{ "ok": [ verdict, … ] }`, one verdict for each statement of the file, in
the order of the file, or `{ "error": "<kind>" }` when the file cannot be
read at all. A verdict is one of three:

| Verdict | When |
|---------|------|
| `"balanced"` | The opening balance and the entries give the closing balance. |
| `{ "unchecked": "<why>" }` | There is nothing to check against. `<why>` is `no_opening`, `no_closing`, `currencies` (a balance or an entry is in another currency than the rest) or `out_of_range`. |
| `{ "unbalanced": { "difference": { "minor": 50, "currency": "EUR" } } }` | They do not. `difference` is the closing balance less the opening balance and the entries: what would have to be added to the entries for the statement to add up. |

A statement that does not add up is an answer of the check and not a failure
to read. The file was read whole, one statement of a file may be unbalanced
while the next is balanced, and the difference is part of the answer. So
`unbalanced` stands among the verdicts under `ok`, with its difference, and is
never an `{ "error": "unbalanced" }`. An implementation whose check raises or
returns an error for it turns that error into this verdict before it compares.

Each entry counts for what the account moved by: its `settled` amount where
it has one, and otherwise its `amount`.

### `options`

`{ "ok": "<message>" }`, the message the options are refused with before
anything is read, or `{ "ok": null }` where they are taken. A year a reader
does not read in, any but a whole number from -32768 to 32767, is refused as
`the year is outside what a reader reads`. A limit's value that is no whole
number of zero or more, or is past the 64-bit signed numbers, is refused as
`a limit is a whole number of zero or more`.

A limit there is not is refused as `there is no limit "<name>"`, and a
format there is not as `there is no format "<name>"`, the name quoted as
Rust's `{:?}` writes a string. Where the name is a slip of a format's, the
nearest within `named`'s standard budget, compared without ASCII's case, the
refusal goes on `; did you mean "<format>"?`.

A `"` is written `\"` and a `\` is `\\`; a tab, a line feed, a carriage
return and U+0000 are `\t`, `\n`, `\r` and `\0`; every other character that
is a control, a format character, private, unassigned, a space other than
U+0020, a separator of lines or paragraphs, or one that extends the grapheme
before it is `\u{…}`, in small hexadecimal digits; and the rest is written
as it is.

A reader looks at the year first, then at the limits, the value of each
before its name, and at the format last, and refuses the first thing that is
wrong. Which of two limits it looks at first is not part of a vector, so
no case names two that are wrong.

A reader that takes its options with the file is handed an empty one. The
runner answers the message where the options are refused as the caller's
mistake (a `TypeError` in TypeScript, a `ValueError` in PHP, a refusal of
the kind `request` from the wasm module), and `null` where the reader gets
as far as the file, whether it reads it or refuses it.

## What a runner also holds

Every file a `read` vector reads without an error is detected as the format
the vector names. A runner asserts that beside the vector's own answer.
