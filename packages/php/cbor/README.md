# nightworksio/lunarlight-cbor

CBOR (RFC 8949) read within bounds, in the one canonical form CTAP2 writes it, as the Rust crate
`lunarlight-cbor` reads it: a passkey's public key in its COSE form, an authenticator's attestation
and the extensions it answers with.

Each is read from bytes an attacker chose, so a reader that takes more than one spelling of a value
lets two readers see two values in the same bytes. Only the canonical form is read: every head in
its fewest bytes, every length given before its item, the keys of a map each after the one before
as bytes compare, text in UTF-8, and no tag, no floating-point number and no simple value but
`false`, `true` and `null`.

```php
use Lunarlight\Cbor\Document;
use Lunarlight\Cbor\Limits;

$key = Document::read($bytes, new Limits())->root()->map();
$algorithm = $key?->integer(3)?->integer()?->toInt();
```

- `Document::read()` reads one item and nothing after it, and `Document::readPrefix()` the item
  bytes begin with, `length()` saying how long it is.
- `Limits` bounds the bytes, how deep maps and arrays nest and how many items are read: 64 KiB, 16
  levels and 4096 items by default. A length or a count past the bytes left is refused at once.
- An `Item` is what its `shape()` says: an `Integer` (from −2⁶⁴ to 2⁶⁴ − 1, an int where one holds
  it), bytes, text, an array, the `Entries` of a map, a boolean or null. `raw()` gives the bytes it
  is written in, as they were handed over.
- A `CborError` names its `reason()`, by the kind every language gives it, and the byte it is
  `at`, and never the bytes.

It answers every vector of `vectors/cbor/`, and holds its bounds and each kind's words to the
crate's `tables.json`.
