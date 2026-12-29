//! The shared vectors of `vectors/gzip/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `input` holds `gzip_hex`, the bytes to read in hex, and may hold any of
//! `output_bytes`, `ratio`, `members`, `empty_blocks`, `name_bytes`, `comment_bytes` and
//! `extra_bytes`, the limit of that name; one it does not hold is the
//! reader's own.
//!
//! `expect` is `{ "ok": { "hex" } }`, the bytes read out in hex, or
//! `{ "error", "place" }`: the kind of the refusal by name, and the place
//! in the input the reader stood at. Each is the answer whole, a bit at a
//! time, and given in pieces of any size.
//!
//! A case below `write/` holds `pieces` instead, what is written, in turn:
//! each `{ "hex" }`, bytes in hex, `times` over where it says so, or
//! `{ "flush": true }`, where what was held back is asked for. Its answer
//! is `{ "ok": { "gzip_hex" } }`, the whole gzip in hex, to the byte.
//!
//! # Where the cases come from
//!
//! A case's first directory says what it is about: `read/` what a packer
//! writes, `hostile/` what is written to mislead or to exhaust, `limits/`
//! an input at a limit and one past it, and `write/` what is packed here.
//! A case named `python-…`
//! is packed by zlib through Python and one named `gzip-…` by `gzip`
//! itself; the others are written a bit at a time. Every input zlib reads
//! is answered as zlib answers it, and every one refused here for anything
//! but a limit is refused by zlib too.
//!
//! The answers below `write/` were worked out by a second implementation
//! of the writer, apart from the crate's, and each was read by zlib as the
//! bytes that went in.

#[cfg(test)]
mod runner {
    use lunarlight_gzip::{Error, Limits, Packer, Unpacker, read, read_bit_by_bit, write};
    use lunarlight_testkit::Seeded;
    use lunarlight_testkit::vectors::{Vector, hex, unhex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector asks: bytes read, or bytes written.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Input {
        Read(Reading),
        Write(Writing),
    }

    /// What is written, piece by piece.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Writing {
        pieces: Vec<Piece>,
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Piece {
        Bytes(Repeated),
        Flush(Flush),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Repeated {
        hex: String,
        times: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Flush {
        flush: bool,
    }

    /// The gzip of `writing`, read again as what went in; and the same,
    /// where nothing was flushed, as the whole written at once.
    fn written(writing: &Writing) -> Json {
        let mut gzip = Packer::new();
        let (mut packed, mut whole) = (Vec::new(), Vec::new());
        let mut flushed = false;
        for piece in &writing.pieces {
            match piece {
                Piece::Bytes(bytes) => {
                    let bytes = unhex(&bytes.hex).unwrap().repeat(bytes.times.unwrap_or(1));
                    packed.extend(gzip.push(&bytes));
                    whole.extend(bytes);
                }
                Piece::Flush(asked) => {
                    assert!(asked.flush, "a piece that is no flush says so");
                    packed.extend(gzip.flush());
                    flushed = true;
                }
            }
        }
        packed.extend(gzip.finish());
        let any = Limits::new().ratio(u64::MAX);
        assert_eq!(both(&packed, any), Ok(whole.clone()), "read again");
        if !flushed {
            assert_eq!(write(&whole), packed, "written at once");
        }
        json!({ "ok": { "gzip_hex": hex(&packed) } })
    }

    /// What a vector reads: the bytes, and the limits it names.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Reading {
        gzip_hex: String,
        output_bytes: Option<u64>,
        ratio: Option<u64>,
        members: Option<usize>,
        empty_blocks: Option<usize>,
        name_bytes: Option<usize>,
        comment_bytes: Option<usize>,
        extra_bytes: Option<usize>,
    }

    impl Reading {
        /// The reader's own limits, with each the vector names in its
        /// place.
        fn limits(&self) -> Limits {
            let own = Limits::new();
            own.output_bytes(self.output_bytes.unwrap_or(own.most_output_bytes()))
                .ratio(self.ratio.unwrap_or(own.most_ratio()))
                .members(self.members.unwrap_or(own.most_members()))
                .empty_blocks(self.empty_blocks.unwrap_or(own.most_empty_blocks()))
                .name_bytes(self.name_bytes.unwrap_or(own.most_name_bytes()))
                .comment_bytes(self.comment_bytes.unwrap_or(own.most_comment_bytes()))
                .extra_bytes(self.extra_bytes.unwrap_or(own.most_extra_bytes()))
        }
    }

    /// What `packed` is read as given `size` bytes at a time, as a
    /// stream gives it.
    fn in_pieces(packed: &[u8], limits: Limits, size: usize) -> Result<Vec<u8>, Error> {
        let mut unpacker = Unpacker::new(limits);
        let mut made = Vec::new();
        for piece in packed.chunks(size) {
            made.extend(unpacker.push(piece)?);
        }
        unpacker.finish()?;
        Ok(made)
    }

    /// What the reader answers, which is what the one that reads a bit
    /// at a time answers, and what is read in pieces of any size.
    fn both(packed: &[u8], limits: Limits) -> Result<Vec<u8>, Error> {
        let answer = read(packed, limits);
        assert_eq!(answer, read_bit_by_bit(packed, limits), "a bit at a time");
        for size in [1, 7, 4096] {
            assert_eq!(in_pieces(packed, limits, size), answer, "by {size}");
        }
        answer
    }

    /// The answer to a vector of `case`, as a vector holds it. Every kind
    /// of case but `write` asks the same, what the bytes are read as, and a
    /// case of no kind this runner knows is refused.
    fn answer(case: &str, input: &Input) -> Json {
        let kind = case.split('/').next();
        let input = match (kind, input) {
            (Some("read" | "hostile" | "limits"), Input::Read(reading)) => reading,
            (Some("write"), Input::Write(writing)) => return written(writing),
            _ => panic!("{case} is no kind of case this runner knows"),
        };
        let packed = unhex(&input.gzip_hex).unwrap();
        match both(&packed, input.limits()) {
            Ok(bytes) => json!({ "ok": { "hex": hex(&bytes) } }),
            Err(error) => json!({ "error": error.kind(), "place": error.place() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/gzip"),
            "gzip",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }

    /// The most cuts and the most changes one vector is read with: every
    /// one of a short vector, and some of a long one.
    const MOST_CUTS: usize = 96;
    const CHANGES: usize = 64;

    /// The most bytes a vector holds to be read cut and changed: one that
    /// reads out megabytes is read whole by both readers, in the test
    /// above.
    const MOST_BYTES: usize = 4096;

    #[test]
    fn every_vector_cut_short_and_changed_is_answered_the_same_by_both_readers() {
        let mut chance = Seeded::new(0x9E37_79B9);
        let mut read = 0_usize;
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/gzip"),
            "gzip",
            |vector: Vector<Input>| {
                let Input::Read(input) = &vector.input else {
                    return (vector.expect.clone(), vector.expect);
                };
                let packed = unhex(&input.gzip_hex).unwrap();
                let limits = input.limits();
                if packed.len() <= MOST_BYTES {
                    let step = packed.len().div_ceil(MOST_CUTS).max(1);
                    for cut in (0..packed.len()).step_by(step) {
                        let _ = both(&packed[..cut], limits);
                        read += 1;
                    }
                    for _ in 0..CHANGES {
                        let mut changed = packed.clone();
                        for _ in 0..=chance.below(3) {
                            let at = chance.below(changed.len());
                            if let Some(byte) = changed.get_mut(at) {
                                *byte ^= 1 << chance.below(8);
                            }
                        }
                        let _ = both(&changed, limits);
                        let most = u64::try_from(chance.below(600)).unwrap();
                        let _ = both(&changed, limits.output_bytes(most));
                        read += 2;
                    }
                }
                (vector.expect.clone(), vector.expect)
            },
        )
        .unwrap();
        assert!(read > 5000, "{read} inputs were read");
    }
}
