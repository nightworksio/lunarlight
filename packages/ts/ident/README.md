# @nightworksio/lunarlight-ident

The standard identifiers a business is given or asked for, each checked
by its issuer's rule and written in its normal form: GTINs, IBANs, EU
VAT numbers, Dutch Chamber of Commerce (KvK) numbers, Dutch postcodes
and phone numbers in E.164's international form. It reads and writes
them as the Rust crate `lunarlight-ident` does, and the shared vectors
in `vectors/ident` hold both to that.

```ts
import { Dialling, Gtin, Iban, Phone, Vat } from '@nightworksio/lunarlight-ident';

Gtin.read('978-0-471-11709-4').fourteen(); // '09780471117094'
Gtin.read('2012345678903').restricted(); // 'region', a shop's own number
Iban.read('nl91 abna 0417 1643 00').text; // 'NL91ABNA0417164300'
Vat.read('GR 094 259 216').text; // 'EL094259216'
Vat.read('NL000099998B57').text; // a sole trader's number, by MOD 97-10
Phone.read('+31 (0)6 1234 5678').text; // '+31612345678'
Phone.readIn('06 1234 5678', Dialling.of(31)!).text; // '+31612345678'
Iban.read('NL91ABNA0417164301'); // throws IdentError, check
```

A barcode, a bank account, a VAT number, a Chamber of Commerce number, a
postcode and a phone number are typed into forms and pasted from
letters, each spelt a dozen ways. Each is read here past the spaces
(no-break and thin ones too), hyphens and dots written between its
groups, in either case, and written one way, so two spellings of one
number are one value.

- `Gtin.read` takes 8, 12, 13 or 14 digits by GS1's check digit, kept at
  their own length; `fourteen()` gives the 14 GS1 keeps every GTIN in,
  and `restricted()` says whether GS1 keeps it out of open trade:
  `region` for prefixes `02` and `20` to `29`, `company` for `04` and a
  GTIN-8's `0` and `2`.
- `Iban.read` takes each country's length from SWIFT's IBAN Registry
  (`IBAN_LENGTHS`) and MOD 97-10, refusing the check digits `00`, `01`
  and `99`, which the standard never gives; `printed()` writes the
  groups of four a person reads.
- `Vat.read` takes a number of a member state, or of Northern Ireland as
  `XI`, by that state's own check. Greece is `EL` in a VAT number and
  `GR` in ISO 3166: a number written with `GR` is read and written with
  `EL`, and `isoOf`, `countryOfPrefix` and `countryOfIso` go between the
  two. A Dutch number holds to either of its two checks, the 11-test of
  a business's number or the MOD 97-10 of a sole trader's. `Vat.readIn`
  reads a number of a country an address names, with its prefix or
  without.
- `Kvk.read` takes the eight digits of a Chamber of Commerce number,
  which have no check digit, a leading zero kept; `Postcode.read` a
  Dutch postcode, written `2601 DC`.
- `Phone.read` takes a number in international form, `+` and 7 to 15
  digits, a trunk digit in brackets after the code left out.
  `Phone.readIn` reads one written for its own country too, under the
  caller's `Dialling`: the country's calling code, its trunk prefix (`0`
  unless `withTrunk` says otherwise, or none) and its exit prefix (`00`
  unless `withExit` says otherwise). `dialledFrom` gives the digits
  dialled for a number in a country.
- `dotAtom`, `beyondAscii`, `hides`, `ATEXT` and `HIDDEN` are the
  grammar of an email address's local part that `schema`, `mail` and
  `prose` read an address by: no character that hides or reorders text
  is part of one.
- Without each country's numbering plan, nothing here tells where a
  phone number's calling code ends, whether the number is given out, or
  whether it reaches a mobile.
- An `IdentError` says which identifier by its `scheme` and why by its
  `kind`: `too_long`, `character`, `empty`, `country`, `length`, `form`,
  `unissued`, `check` or `national`. It holds nothing of the text, as an
  account or a phone number is a person's data.
