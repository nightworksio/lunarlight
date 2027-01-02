# @nightworksio/lunarlight-bytes

**Internal.** This package is a part of the Lunarlight packages that read
binary structures. It is published because they depend on it, and it
promises nothing to anyone else: its exports change with them, without
notice.

Those packages are each one that lists it among its dependencies. It is
the twin of the Rust crate `lunarlight-bytes`, and answers its vectors in
`vectors/bytes/`:

- `ByteReader`: the bytes of a binary structure read from the front,
  big-endian, each read refused through the caller's own refusal where too
  few are left, and taking nothing then: a number of bytes, a number in
  one, two, four or eight bytes, a field one byte or two count
  (`countedU8`, `countedU16`), what is left, and the end.
- `isLowerHex`: whether a text is hexadecimal digits in lower case alone,
  as a digest's name and a trace's ids are written.
- `digits`, `leadingDigits` and `decimal`: whether a text or its bytes
  are ASCII digits, how many it starts with, and the number they write
  within a `bigint` bound, refused past it, as the crate reads them.

What else the packages share, text as bytes and bytes as text among it, is
`@nightworksio/lunarlight-shared`'s.
