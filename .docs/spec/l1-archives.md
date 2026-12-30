# Lunarlight — specification, L1 archives

Part of [SPEC.md](../../SPEC.md), whose section 2.2 places every layer
and says what a component of each may use. These are the values that
read an archive and what it is packed in; the other values that read a
written form are in [L1 formats](l1-formats.md).

## L1 `lunarlight-tar` (Rust only)

- tar archives read from bytes, so that a release, a plugin or a backup a
  stranger packed is known whole before any of it is written. Nothing
  touches a disk: bytes go in and entries come out.
- `read` reads an archive into its entries, in order, within `Limits`.
  An `Entry` has its path, its `EntryKind`, its mode as twelve bits, its
  size and its bytes, borrowed from the archive. POSIX ustar with its
  prefix, GNU tar's format and the first tar's are read, with pax
  records for `path` and `size` and GNU's long names. A pax path is read
  before a GNU long name, and a global pax header names no entry.
- A path is relative and parted by `/`. One that is absolute, names a
  drive, holds `..`, a `\` or a NUL, is no UTF-8 or names nothing is
  refused: the rule of `glob`'s `stays_below`. Its empty and `.`
  segments are passed over, and so is the directory itself, as `./`
  names it.
- The path that is told is held to the rule too, so `./C:x`, which is
  `C:x` without its `.`, is refused as `absolute`. An entry that is made
  for writing is held to the same reading, so what is written is read.
- An `EntryKind` is `file`, `directory`, `hard_link`, `symbolic_link`,
  `character_device`, `block_device` or `fifo`. Only a file holds bytes,
  and any other entry whose header or pax record says a size that is not
  0 is refused as `header`, since readers part over those bytes. No link
  is followed or made, and a link's target is not read.
- A header's checksum is the sum of its bytes as unsigned numbers. An
  archive ends at two empty blocks; one that ends before them, or with a
  pax header or a long name no entry follows, is refused as `truncated`.
- `Limits` bound the entries (65 536), the bytes of one entry and of all
  together (a gibibyte each, a pax header's and a long name's counted),
  a path's bytes (4096) and its depth (64). A size is held to its limit
  before its bytes are looked for.
- A refusal is an `Error`, `lines`' `ByteRefusal`, of a `Kind` and at
  `at()` the number of the header it was found at, counted from 1: `too_many_entries`, `entry_too_large`,
  `too_large`, `path_too_long`, `too_deep`, `absolute`, `parent`,
  `backslash`, `nul`, `empty_path`, `not_text`, `checksum`, `header`,
  `truncated` and `unsupported`. A sparse file, and a type of entry of a
  writer's own, are `unsupported`.
- `write` writes entries as a ustar archive that `read` reads as them
  again: a directory named with a `/` at its end, a name longer than a
  header's 100 bytes in a pax record before its entry, no owner and no
  time, so the same entries are the same bytes. `Entry::file` and
  `Entry::of` make an entry to write, its path held to the same rule. A
  link is written with no target.
- An `Error` holds nothing of the archive, and an `Entry` prints its
  kind, its mode and its size, never its path or its bytes.
  The error explains itself behind `problem`. Vectors under
  `vectors/tar/`, those named `python-…` written by Python's `tarfile`
  and those below `write/` read by it.
  Fuzz target `tar_read`.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.

## L1 `lunarlight-gzip` (Rust only)

- gzip read and written from bytes to bytes, whole or in pieces, so that
  what a stranger packed is bounded before it is unpacked. Nothing touches
  a disk. The inflate and the deflate are the crate's own.
- `read` reads the members of RFC 1952, one after the other, and answers
  the bytes they hold together. A member is a header, a deflate stream
  of RFC 1951 and its CRC-32 and size. What follows the last member must
  be a member: anything else is refused as `magic` or `truncated`.
- Deflate's three block types are read: stored, the fixed code, and a
  block's own code. A code is refused as `over_subscribed` where its
  lengths give more codes than their bits hold, and as `incomplete`
  where they leave some that are no symbol's. The code that lengths are
  written in must be whole; the other two may have no symbol, or one of
  one bit. A match that starts before its own member's first byte is
  `distance`.
- `Limits` bound the bytes read out (a gibibyte), how many are read out
  for each that went in (512; deflate packs at most 1032 to one), the
  members (16 384, any other a caller sets), the blocks that hold nothing (16 384, in all members
  together), and a header's name, comment and extra field (4096 bytes
  each). The lesser of the first two is held before a byte is made, and
  is the kind said: `too_large` or `ratio`.
- Reading costs no more than the bytes that go in and come out: the
  fixed code is made once for a read, a block's own code in one pass
  over its lengths, and a block that gives no byte is counted.
- The bits are read many at once. Bytes are taken ahead into a window,
  and a symbol is looked up in a table of the bits to come: nine bits
  for a literal or a length, six for a distance.
- A code longer than its table is walked from the same bits, and a match
  is read out a run at a time.
- `read_bit_by_bit` reads the same blocks one bit at a time. The tests
  and `gzip_read` hold the two to the same bytes, the same kind of
  refusal and the same place.
- An `Unpacker` reads a stream: `push` takes a piece and answers the
  bytes it makes ready, and `finish` holds that the input ended where a
  member does. `read` is the same reader given the whole input at once.
- The `Unpacker` reads in steps: a header's field, a block's codes, a
  symbol, a stored block, a member's end. A step cut short by a piece is
  read again once the next has come. It keeps 32 KiB of what it made,
  which a match may reach back to, and what came of the step that waits.
- Its pieces are what `read` answers of the whole, and so is its refusal,
  wherever the input was cut. The ratio is held to the bytes given so
  far: what would pass it waits for more, and is refused at `finish`.
  The vectors and `gzip_read` read every input in pieces as well.
- A header's own checksum is held where it has one, a flag gzip keeps
  for later is `flags`, and a method that is not deflate is `method`. A
  name, a comment, a time and an extra field are read past.
- A refusal is an `Error`, `lines`' `ByteRefusal`, of a `Kind` and at
  `at()` a place: the first byte of the input not wholly read. The kinds are `too_large`, `ratio`,
  `too_many_members`, `too_many_empty_blocks`, `name_too_long`, `comment_too_long`,
  `extra_too_long`, `magic`, `method`, `flags`, `header_checksum`,
  `block_type`, `stored_length`, `lengths`, `over_subscribed`,
  `incomplete`, `symbol`, `distance`, `checksum`, `size` and `truncated`.
  The error holds nothing of the bytes, and explains itself behind
  `problem`.
- `write` packs bytes as one member, and a `Packer` those of a stream:
  `push` takes a piece, `flush` packs what was held back for a reader that
  waits, and `finish` ends the member. It holds at most 64 KiB.
- What is written is the same on every host and at every time. The header
  says no time, no name and no system, and a block is 32 KiB of the bytes
  wherever the pieces were cut, unless a flush ends it sooner.
- A block is stored, packed by the fixed code or by one of its own,
  whichever is the fewest bits. So the gzip is longer than the bytes by at
  most 20 bytes and 6 for each 32 KiB, begun or whole.
- A match is looked for at 32 places at most, within 32 KiB and 258 bytes
  long, so packing costs no more for bytes written to slow it down. A code
  is held to deflate's 15 bits by package-merge.
- A run of one byte packs a thousand times, past the ratio `read` takes by
  default. A length tells how alike the parts are, so an answer that holds
  a secret beside what a stranger chose is not packed.
- Vectors under `vectors/gzip/`: those named `python-…` packed by zlib
  and `gzip-…` by `gzip`, and every input zlib reads answered as zlib
  answers it. Those below `write/` are held to the byte. Fuzz targets
  `gzip_read` and `gzip_write`.
- What each refusal says is a message of the crate's catalog, and
  `said()` its id with its arguments.
