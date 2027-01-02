# ident

Standard identifiers read and written in their normal form: GTINs, IBANs,
the VAT numbers of the EU's member states and of Northern Ireland, Dutch
Chamber of Commerce (KvK) numbers, Dutch postcodes and phone numbers in
E.164's international form, two of the sums they are checked by, the 11-test
and ISO 7064's MOD 97-10, and the calendar a birth date is held to.

The shape of each case's `input` and `expect` is written at the head of
`crates/lunarlight-ident/tests/vectors.rs`.

## Where the numbers come from

Every check digit a case expects was worked out by hand from the rule its
issuer publishes, and every verdict was held against python-stdnum's, but
where a case says otherwise. Where a standard or an issuer gives an example
of its own, a case uses it.

| Directory | Examples of the standards and issuers | Worked out |
|-----------|---------------------------------------|------------|
| `gtin/` | `6291041500213`, the example of GS1's *How to calculate a check digit manually*; `9521234543213`, under prefix 952, which GS1 keeps for demonstrations and examples; `978-0-471-11709-4`, a book's ISBN | the rest, by GS1's modulo 10. The restricted prefixes are the GS1 General Specifications': `02` and `20` to `29` within a region, `04` within a company, and a GTIN-8's `0` and `2` within a company |
| `iban/` | one of each country from SWIFT's IBAN Registry, from Norway's 15 characters to Russia's 33, and `GB82WEST12345698765432`, the example of ISO 13616 | the check digits `97`, `98` and `02`, and the `00`, `01` and `99` that pass MOD 97-10 with them and are never given out |
| `vat/` | the examples the tax administrations give, as python-stdnum collects them, and `NL000099998B57`, the Belastingdienst's own example of a sole trader's number since 2020 | a number for each branch of a check: each kind of Spanish number, each person's number of Bulgaria, Czechia, Latvia and Slovakia, a Monaco number of France, Ireland's old form with `+` and `*`, the remainders of Northern Ireland's newer numbers, and a Dutch number that holds to both checks; and each edge a check turns on: a number of zeros alone, which passes most sums and is never given out, a Belgian check of `97`, a Czech birth number whose first nine digits leave 10 on each side of 1985, a French key of `A` and a digit and one of `FR` read without the prefix, Italy's offices `000`, `001` and `100`, a check digit of `0` and of more, the shortest and longest Romanian number, and a personal number born on 29 February of each century it reads |
| `kvk/` | none: a KvK number has no check | made up |
| `postcode/` | `2601 DC`, and `SA`, `SD` and `SS`, the letters never given out | the rest |
| `phone/` | Ofcom's `020 7946 0000` to `0999`, kept for drama, and North America's `555-0100` to `555-0199`, kept for fiction | the Dutch `06 1234 5678` and the rest, each in each way it is written |
| `eleven/` | none: the 11-test is a sum, which no issuer gives examples of | each, by the weights 9 down to 2 and -1, and a run of digits one off, two swapped or of another length |
| `date/` | none: the Gregorian calendar is a rule, which no issuer gives examples of | each month's last day and the day after it, and 29 February of a year of each kind: a multiple of 4, of 100 and of 400, and none |
| `mod97/` | `GB82WEST12345698765432`, the example of ISO 13616, and `RF18539007547034`, the example of a creditor's reference in ISO 11649, each with its first four characters moved to its end | the rest |

## Where a verdict differs from python-stdnum's

python-stdnum takes each of these, and these vectors do not:

- a GTIN written in full-width digits, which are no ASCII digits;
- an IBAN whose check digits are `00`, `01` or `99`: MOD 97-10 gives `02`
  to `98`, and the other three pass only where `97`, `98` or `02` do;
- a Belgian VAT number whose check is `00`, `98` or `99`: its check is 97
  less what the first eight digits leave modulo 97, `01` to `97`, and
  the other three pass the sum only where `97`, `01` or `02` do;
- a postcode written after `NL-`, the country's old prefix in an address;
- a Dutch VAT number of fewer than nine digits before its `B`, which it
  fills with zeros, where the Belastingdienst writes nine;
- a Romanian VAT number of thirteen digits, a person's CNP, where VIES
  takes two to ten;
- a Northern Irish number of eleven characters, `GD8888` or `HA8888` and
  five digits, which VIES does not list.

And a GTIN with a dot between its groups is read here, as every
identifier's dots are, where python-stdnum refuses it.
