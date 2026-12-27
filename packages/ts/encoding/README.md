# @nightworksio/lunarlight-encoding

**Internal.** This package is a part of the Lunarlight packages that write
bytes as text. It is published because they depend on it, and it promises
nothing to anyone else: its exports change with them, without notice.

It holds the one copy of the byte codecs those packages share, each
answering as the Rust crate `lunarlight-encoding` does:

- `base64`, `base64Unpadded`, `base64url` and `base64urlPadded`: Base64 in
  its four spellings, the standard alphabet or the URL-safe one, with
  padding or without. `fromBase64`, `fromBase64Unpadded`, `fromBase64url`
  and `fromBase64urlPadded` each read one of them back, and answer
  `undefined` for a text its encoder does not write: a value has one text.
  `fromBase64Into` and `fromBase64urlInto` read into a buffer the caller
  holds.
- `base64Bcrypt` and `fromBase64Bcrypt`: bcrypt's own base64, without
  padding, as a bcrypt hash writes its salt and its hash.
- `fromLenientBase64`: the one reader that takes more than an encoder
  writes, for a text nobody here wrote. It reads the standard alphabet with
  its padding whole, in part or missing, and with bits set past the last
  byte, and refuses everything else.
- `BASE64_ALPHABET`, `BASE64URL_ALPHABET` and `BCRYPT_ALPHABET`: the
  three alphabets, each character at the place of its value.
- `hex` and `hexUpper`: bytes as hexadecimal digits, two to a byte.
  `fromHex` reads them back in either case and `fromLowerHex` in lower case
  alone; each answers `undefined` for an odd digit, a space, a `0x` or any
  other character. `hexDigit` is the value of one digit.
- `percentEncode`, `percentForm` and `percentDecode`: percent-encoding over
  bytes, with `UNRESERVED` and `FORM_KEPT`, the two sets an encoder keeps.
  `percentEscape` writes one escape and `unescaped` reads one, for an
  encoder or a decoder with a rule of its own.

It needs no other package. The vectors of `vectors/encoding/` are answered
by `test/answer.ts`, and the two sets are held to the crate's `tables.json`.
