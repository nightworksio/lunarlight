# lunarlight-statement

Layer 2, engines: reading the statement files a bank exports into one
model.

CAMT.053, MT940, CODA and each bank's CSV say the same things in
different dialects, and every bank bends its dialect a little. The
readers turn each into one `Statement`, which can be
checked against the balances it states. Amounts are
whole minor units and a currency code, never a float. It reads files a
person exported. It logs in nowhere.

## What a reader promises

- **It does not panic and it does not grow without bound.** A file is
  untrusted. Every reader holds it to `Limits`, counts amounts with
  checked arithmetic, and answers anything it cannot read with an
  `Error`.
- **It says where, never what.** An `Error` carries a line number or a
  limit and no content of the file, so it can be shown or logged as it
  is.
- **It adds nothing.** What a file does not state is `None`. Deciding
  what kind of payment an entry is, or tidying a narrative, is the
  application's work.

The PHP extension and the TypeScript package answer the same cases,
in `vectors/statement/`.

With the `problem` feature, which is off by default, an `Error` and an
`Unbalanced` explain themselves as a `lunarlight_problem::Problem`.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is source-available under the
[Hippocratic License 3.0](../../LICENSE.md), which is not an open-source
licence; [NOTICE.md](../../NOTICE.md) says why.
