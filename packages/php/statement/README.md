# nightworksio/lunarlight-statement

Reads the statement files banks export: CAMT.052, .053 and .054, MT940, CODA,
the activity export of a PayPal account, and the CSV exports of ASN Bank, ING
in the Netherlands, N26 and Revolut. It answers as the Rust crate
`lunarlight-statement` does, and the shared vectors in `vectors/statement` hold
both to that. PHP 8.4 on 64 bits and `nightworksio/lunarlight-bytes`.

```php
use Lunarlight\Statement\Options;
use Lunarlight\Statement\Reader;

foreach (Reader::read(file_get_contents('export.xml'), new Options(year: 2026)) as $statement) {
    $statement->toArray();  // the account, the period, the balances, every entry
    $statement->check();    // 'balanced', ['unchecked' => …] or ['unbalanced' => …]
}
```

- `Format::detect` names the format of a file by how it starts, without
  reading an entry. `Format::named` takes a format by its name, and refuses
  one there is not with a `ValueError`, `there is no format "<name>"`.
  `Reader::read` reads a file as the `Format` it is given, or as the one it
  is detected to be.
- `Options` holds the year a file is read in, which settles a two-digit year,
  and the ceilings a file is held to: its bytes, the bytes of a line, its
  lines, the bytes of a field, its entries, and how deep an XML document
  nests. A ceiling that is not named keeps its default, and one there is not
  is refused with a `ValueError`, `there is no ceiling "<name>"`. A name is
  quoted in either as Rust's `{:?}` writes a string, in the words of every
  language.
- A `Statement` is the model as every language writes it: `toArray()` has
  every key, `null` where the file states nothing, and `toJson()` is the same
  with the `raw` of an entry an object. An amount is whole minor units of its
  currency, and a day is `YYYY-MM-DD`.
- `check()` holds the opening balance and the entries to the closing balance.
  A statement that does not add up is an answer and no failure.
- A file that cannot be read is an `Unreadable`, with its `kind`, the name the
  refusal has in every language. Its message says where, and never what the
  file holds.

A file is what someone uploaded. It is held to its ceilings before it is read,
and an XML document that declares a document type, names an entity or nests
deeper than its ceiling is refused, so nothing it declares is expanded and
nothing outside it is fetched. The bytes of a file are a `SensitiveParameter`.

A CSV names its columns in any case, so a header is put in small letters as
Unicode does it, from `data/lower.txt`, whose [README](data/README.md) says
where it comes from.

## With `ext-lunarlight`

The extension is the Rust engine compiled, and is only faster. Where it is
loaded and says it is of this package's version, every class hands its work to
it, and answers as it does without it: nothing in the code that uses them
changes, and the vectors are run both ways.

## Lunarlight

One of [Lunarlight](../../../README.md)'s independent components: take it
alone. It is source-available under the
[Hippocratic License 3.0](../../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../../NOTICE.md) says why.
