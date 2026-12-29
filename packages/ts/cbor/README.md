# @nightworksio/lunarlight-cbor

CBOR (RFC 8949) read within bounds, in its one deterministic form, as the Rust crate
`lunarlight-cbor` reads it: a passkey's public key in its COSE form, an authenticator's attestation
and the extensions it answers with.

Each is read from bytes an attacker chose, so a reader that takes more than one spelling of a value
lets two readers see two values in the same bytes. Only the deterministic form of RFC 8949 §4.2.1
is read:

- every head in its fewest bytes;
- every length given before its item;
- the keys of a map each after the one before as their encoded bytes compare (RFC 8949's
  bytewise order; CTAP2 puts a shorter key first, which agrees for integer and text keys and
  differs only for an array or a map as a key);
- text in UTF-8;
- no tag, no floating-point number and no simple value but `false`, `true` and `null`.

```ts
import { Document, Limits } from '@nightworksio/lunarlight-cbor';

const key = Document.read(bytes, new Limits()).root().map();
const algorithm = key?.integer(3)?.integer()?.toNumber();
```

- `Document.read()` reads one item and nothing after it, and `Document.readPrefix()` the item bytes
  begin with, `length()` saying how long it is. The bytes are copied as they are read.
- `Limits` bounds the bytes, how deep maps and arrays nest and how many items are read: 64 KiB, 16
  levels and 4096 items by default. A length or a count past the bytes left is refused at once.
- An `Item` is what its `shape()` says: an `Integer` (from −2⁶⁴ to 2⁶⁴ − 1, a bigint always and a
  number where one holds it exactly), bytes, text, an array, the `Entries` of a map, a boolean or
  null. `raw()` gives the bytes it is written in, as they were handed over.
- A `CborError` names its `kind`, the same in every language, and the byte it is `at`, and never the
  bytes.

It answers every vector of `vectors/cbor/`, in Node and inside workerd, and holds its bounds and each
kind's words to the crate's `tables.json`.
