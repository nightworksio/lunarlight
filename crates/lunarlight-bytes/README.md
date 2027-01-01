# lunarlight-bytes

Layer 0, base: the bytes of a binary structure read from the front,
big-endian, each read taking what it names or nothing.

An authenticator's data, a TPM's structures, a coded body's header and a
sealed box are each a run of fields: a fixed number of bytes, a number
written big-endian, or a field whose length is written before it.

Each is read from bytes another party chose, so a read that runs past the
end must be refused, and a length the bytes only claim must not be
trusted beyond what is left. A `Reader` reads them that way: each read
takes the bytes it names, or is refused and takes nothing, so a structure
cut short is refused by the read that runs out, and by nothing else.

```rust
use lunarlight_bytes::{Error, Reader};

let mut reader = Reader::new(&[7, 0, 1, 0, 2, 0xaa, 0xbb]);
assert_eq!(reader.byte(), Ok(7));
assert_eq!(reader.u16(), Ok(1));
assert_eq!(reader.counted_u16(), Ok(&[0xaa, 0xbb][..]));
assert_eq!(reader.end(), Ok(()));
assert_eq!(reader.u32(), Err(Error::Short));
```

- `Reader::take` and `Reader::array`, a number of bytes as a slice
  and as an array; `Reader::byte`, `Reader::u16`, `Reader::u32`
  and `Reader::u64`, a number written big-endian in one, two, four and
  eight bytes.
- `Reader::counted_u8` and `Reader::counted_u16`, a field one byte
  or two count: its length, big-endian, then that many bytes, as TLS, a
  coded body's key id and a TPM's sized buffers write one.
- `Reader::left`, what is not read yet, and `Reader::end`, which
  refuses where anything is: nothing may follow a structure.
- `Error`, why a read was refused, which holds nothing of the bytes,
  so it may be shown wherever they may not.
- `is_lower_hex`, whether a text is written as hexadecimal digits in
  lower case alone, as a digest's name and a trace's ids are: the one
  test every layer above asks of such a value, so it is written once.
- `digits`, `leading_digits` and `decimal`: whether a text is
  ASCII digits, how many it starts with, and the number they write
  within a bound the caller names, refused past it: what every reader
  of a count, a port or a date's field asks, so it is written once.

The reader holds no bound of its own: it never allocates, and a length
is held to what is left before anything is taken. It names nothing. The
answers are in `vectors/bytes/`, for every implementation that reads
them.

## Lunarlight

One of [Lunarlight](../../README.md)'s independent components: take it alone,
and it brings only the components below it. It is open source under the
[MIT licence](../../LICENSE-MIT) or the [Apache License 2.0](../../LICENSE-APACHE),
as you choose.
