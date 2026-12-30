//! The shared vectors of `vectors/lines/`, run through this crate.
//!
//! # The shape of a vector
//!
//! Every `input` has `ends`: `"all"` for `\n`, `\r\n` and a lone `\r`, or
//! `"newline"` for `\n` and `\r\n` alone. Without `ends`, every line end
//! counts. Every `input` but a `decode/…` or `refusal/…` one has `text`.
//! A unit is `"byte"`, `"char"` or `"utf16"`. Lines and columns count from
//! 1, and offsets and ranges are in bytes from 0, a range as `[start,
//! end]`.
//!
//! - `map/…`: `expect` is `{ "ok": { "lines", "offsets" } }`. `lines` is
//!   every line of the text, first to last, as `{ "content", "whole" }`:
//!   its bytes without and with its line end. `offsets` is every offset
//!   from 0 to the end of the text, the end included, as `{ "offset",
//!   "line", "byte", "char", "utf16" }`: its line and its column in each
//!   unit, or `null` for a unit in which it has none. An implementation
//!   also finds each offset again from its line and each of its columns.
//! - `position/…`: `input` adds `offset` and `unit`. `expect` is
//!   `{ "ok": { "line", "column" } }`.
//! - `offset/…`: `input` adds `line`, `column` and `unit`. `expect` is
//!   `{ "ok": <offset> }`.
//! - `line/…`: `input` adds `offset`, which may be past the end. `expect`
//!   is `{ "ok": <line> }`, found with and without an index.
//! - `end/…`: `input` is `text` and `ends`. `expect` is `{ "ok": <end> }`:
//!   the line end the text's first line ends in, `"lf"`, `"crlf"` or
//!   `"cr"`, or `null` for a text of one line.
//! - `measure/…`: `input` is `text` alone. `expect` is `{ "ok": { "bytes",
//!   "utf16", "chars", "graphemes" } }`: how long the whole text is in
//!   each measure, a grapheme being Unicode's extended grapheme cluster.
//!   An implementation also holds the text to each length, which it fits,
//!   and to one less, which it does not.
//! - `shorten/…`: `input` adds `most` and `ellipsis`. `expect` is
//!   `{ "ok": { "bytes", "utf16", "chars", "graphemes" } }`: the text held
//!   to `most` in each measure, as it is where it fits and otherwise cut
//!   between graphemes, the white space before the cut left out and the
//!   ellipsis after it, or `null` where the ellipsis is longer than `most`
//!   or no grapheme but white space fits beside it. An implementation
//!   also holds each text it answers to `most`.
//! - `decode/…`: `input` is `hex`, the bytes, and `most`, the most bytes
//!   read, with `ends`, and what the bytes may be besides UTF-8: `utf16`,
//!   `true` for UTF-16 told by its byte order mark; `first`, the one ASCII
//!   character the format starts with, which tells UTF-16 without a mark
//!   too; and `windows_1252`, `true` for bytes that are not UTF-8 read as
//!   Windows-1252. Each is off when left out. `expect` is `{ "ok": { "text",
//!   "encoding", "marked", "lines" } }`: the text, the encoding it was read
//!   in as WHATWG names it (`utf-8`, `utf-16le`, `utf-16be` or
//!   `windows-1252`), whether a byte order mark was left out of it, and the
//!   bytes each line of the text was read from, first to last, as a range
//!   of the bytes, its line end included. An implementation also reads the
//!   text's end back to the end of the bytes.
//! - `refusal/…`: `input` is `hex`, the bytes, which need not be UTF-8,
//!   with `ends`, and `at`, the byte a reader refuses them at, which may
//!   be past the end. `expect` is `{ "ok": <line> }`: the line of the
//!   refusal, counted over all the bytes before `at`, so a byte that is no
//!   text ends no line and hides none. An implementation also keeps `at`
//!   as it is, and finds the same line in the text where the bytes are
//!   UTF-8.
//! - `without/…`: `input` adds `ranges`, the bytes taken out of the text,
//!   `[start, end]`. `expect` is `{ "ok": <text> }`, what is left, where
//!   each is of whole characters of the text and starts at or after the
//!   one before it, and otherwise the error of the first that is not.
//!   One that ends before it starts, or starts before the one before it,
//!   is `out_of_order`; one that ends past the end of the text is
//!   `past_end`; and one that starts or ends inside a character is
//!   `inside_character`.
//!
//! An error is its kind: `past_end`, `inside_character`, `no_line`,
//! `no_column` or `out_of_order`; and of `decode/…`, `too_large`, `not_utf8`,
//! `lone_surrogate` or `odd_length`. Each of `decode/…` but `too_large`
//! names where it is, beside its kind: `at`, the byte of the bytes, its
//! mark counted, and `line`, the line the text read before it ends on.

#[cfg(test)]
mod runner {
    use std::fmt;

    use lunarlight_lines::{
        Decoding, Ends, Error, LineEnd, Lines, Measure, Position, Reason, Refusal, Unit, first_end,
        line_of, split, without,
    };
    use lunarlight_testkit::vectors::{Vector, unhex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        #[serde(default)]
        text: String,
        #[serde(default)]
        ends: Ending,
        offset: Option<usize>,
        line: Option<usize>,
        column: Option<usize>,
        unit: Option<Counted>,
        hex: Option<String>,
        most: Option<usize>,
        #[serde(default)]
        utf16: bool,
        first: Option<char>,
        #[serde(default)]
        windows_1252: bool,
        at: Option<usize>,
        ellipsis: Option<String>,
        /// The bytes taken out of the text, each as `[start, end]`.
        #[serde(default)]
        ranges: Vec<[usize; 2]>,
    }

    #[derive(Deserialize, Default, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Ending {
        #[default]
        All,
        Newline,
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Counted {
        Byte,
        Char,
        Utf16,
    }

    impl From<Ending> for Ends {
        fn from(ending: Ending) -> Self {
            match ending {
                Ending::All => Self::All,
                Ending::Newline => Self::Newline,
            }
        }
    }

    impl From<Counted> for Unit {
        fn from(counted: Counted) -> Self {
            match counted {
                Counted::Byte => Self::Byte,
                Counted::Char => Self::Char,
                Counted::Utf16 => Self::Utf16,
            }
        }
    }

    impl Input {
        fn lines(&self) -> Lines<'_> {
            Lines::with_ends(&self.text, self.ends.into())
        }

        fn unit(&self) -> Unit {
            self.unit.expect("the vector names a unit").into()
        }

        fn offset(&self) -> usize {
            self.offset.expect("the vector names an offset")
        }
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        let answered = if case.starts_with("map/") {
            Ok(mapped(input))
        } else if case.starts_with("position/") {
            input
                .lines()
                .position(input.offset(), input.unit())
                .map(|at| json!({ "line": at.line, "column": at.column }))
        } else if case.starts_with("offset/") {
            let line = input.line.expect("the vector names a line");
            let column = input.column.expect("the vector names a column");
            let position = Position::new(line, column);
            input.lines().offset(position, input.unit()).map(Json::from)
        } else if case.starts_with("line/") {
            Ok(Json::from(line(input)))
        } else if case.starts_with("end/") {
            let end = first_end(&input.text, input.ends.into());
            Ok(Json::from(end.map(LineEnd::name)))
        } else if case.starts_with("measure/") {
            Ok(measured(&input.text))
        } else if case.starts_with("shorten/") {
            Ok(shortened(input))
        } else if case.starts_with("decode/") {
            return decoded(input);
        } else if case.starts_with("refusal/") {
            Ok(Json::from(refused(input)))
        } else if case.starts_with("without/") {
            let ranges = input.ranges.iter().map(|&[start, end]| start..end);
            without(&input.text, input.ends.into(), ranges).map(Json::from)
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    /// The text the vector's bytes are read as, or why they are not.
    fn decoded(input: &Input) -> Json {
        let hex = input.hex.as_deref().expect("the vector names its bytes");
        let bytes = unhex(hex).expect("the bytes are hex");
        let mut decoding =
            Decoding::new(input.most.expect("the vector names a bound")).ends(input.ends.into());
        if input.utf16 {
            decoding = decoding.utf16();
        }
        if let Some(first) = input.first {
            let first = u8::try_from(first).expect("the first character is one byte");
            decoding = decoding.starting_with(first);
        }
        if input.windows_1252 {
            decoding = decoding.windows_1252();
        }
        match decoding.decode(&bytes) {
            Ok(decoded) => {
                let text = decoded.text();
                assert_eq!(decoded.source_offset(text.len()), bytes.len(), "{hex}");
                let lines = split(text, input.ends.into()).map(|line| {
                    let start = decoded.source_offset(line.whole.start);
                    let end = start + decoded.source_len(line.whole);
                    json!([start, end])
                });
                json!({ "ok": {
                    "text": text,
                    "encoding": decoded.encoding().name(),
                    "marked": decoded.marked(),
                    "lines": lines.collect::<Vec<_>>(),
                } })
            }
            Err(error) => match (error.at(), error.line()) {
                (Some(at), Some(line)) => json!({ "error": error.kind(), "at": at, "line": line }),
                _ => json!({ "error": error.kind() }),
            },
        }
    }

    /// A reader's kind of refusal, of a format whose lines end at every
    /// line end where `ALL`, and at `\n` and `\r\n` alone where not.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Refused<const ALL: bool>;

    impl<const ALL: bool> Reason for Refused<ALL> {
        const ENDS: Ends = if ALL { Ends::All } else { Ends::Newline };

        fn name(self) -> &'static str {
            "refused"
        }
    }

    impl<const ALL: bool> fmt::Display for Refused<ALL> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("the bytes are refused")
        }
    }

    /// The line a refusal of the vector's bytes at its byte is on.
    fn refused(input: &Input) -> usize {
        let hex = input.hex.as_deref().expect("the vector names its bytes");
        let bytes = unhex(hex).expect("the bytes are hex");
        let at = input.at.expect("the vector names the byte refused");
        match input.ends {
            Ending::All => line_of_refusal(Refused::<true>, &bytes, at),
            Ending::Newline => line_of_refusal(Refused::<false>, &bytes, at),
        }
    }

    /// The line of the refusal for `kind` at the byte `at` of `bytes`,
    /// which keeps `at` as it is and, where the bytes are a text, is the
    /// refusal of the text.
    fn line_of_refusal<K: Reason + PartialEq>(kind: K, bytes: &[u8], at: usize) -> usize {
        let refusal = Refusal::in_bytes(kind, bytes, at);
        assert_eq!(refusal.at(), at, "the refusal moved its byte");
        if let Ok(text) = std::str::from_utf8(bytes) {
            assert_eq!(
                refusal,
                Refusal::new(kind, text, at),
                "the bytes and the text disagree"
            );
        }
        refusal.line()
    }

    /// How long `text` is in each measure, which it fits and is one too
    /// long for.
    fn measured(text: &str) -> Json {
        let lengths = Measure::ALL.map(|measure| {
            let length = measure.count(text);
            assert!(measure.fits(text, length), "{}", measure.name());
            if let Some(less) = length.checked_sub(1) {
                assert!(!measure.fits(text, less), "{}", measure.name());
            }
            (measure.name().to_owned(), Json::from(length))
        });
        Json::Object(lengths.into_iter().collect())
    }

    /// The text held to the vector's `most` in each measure, each answer
    /// fitting it.
    fn shortened(input: &Input) -> Json {
        let most = input.most.expect("the vector names the most");
        let ellipsis = input
            .ellipsis
            .as_deref()
            .expect("the vector names an ellipsis");
        let texts = Measure::ALL.map(|measure| {
            let short = measure.shortened(&input.text, most, ellipsis);
            if let Some(short) = &short {
                assert!(measure.fits(short, most), "{} {short}", measure.name());
            }
            (
                measure.name().to_owned(),
                Json::from(short.map(std::borrow::Cow::into_owned)),
            )
        });
        Json::Object(texts.into_iter().collect())
    }

    /// The line of the vector's offset, which the index and the walk agree
    /// on.
    fn line(input: &Input) -> usize {
        let indexed = input.lines().line_of(input.offset());
        let walked = line_of(&input.text, input.ends.into(), input.offset());
        assert_eq!(indexed, walked, "the index and the walk disagree");
        indexed
    }

    /// Every line and every offset of the text.
    fn mapped(input: &Input) -> Json {
        let lines = input.lines();
        let walked: Vec<_> = split(&input.text, input.ends.into()).collect();
        let indexed: Vec<_> = (1..=lines.count()).filter_map(|n| lines.line(n)).collect();
        assert_eq!(walked, indexed, "the index and the walk disagree");
        let ranged = indexed.iter().map(|line| {
            json!({
                "content": [line.content.start, line.content.end],
                "whole": [line.whole.start, line.whole.end],
            })
        });
        let offsets = (0..=input.text.len()).map(|offset| {
            let column = |unit: Unit| match lines.position(offset, unit) {
                Ok(at) => {
                    assert_eq!(at.line, lines.line_of(offset), "{offset} {unit:?}");
                    assert_eq!(lines.offset(at, unit), Ok(offset), "{at} {unit:?}");
                    Json::from(at.column)
                }
                Err(Error::InsideCharacter { .. }) => Json::Null,
                Err(error) => panic!("{offset} {unit:?}: {error}"),
            };
            json!({
                "offset": offset,
                "line": lines.line_of(offset),
                "byte": column(Unit::Byte),
                "char": column(Unit::Char),
                "utf16": column(Unit::Utf16),
            })
        });
        json!({
            "lines": ranged.collect::<Vec<_>>(),
            "offsets": offsets.collect::<Vec<_>>(),
        })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/lines"),
            "lines",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
