//! The shared vectors of `vectors/lines/`, run through this crate.
//!
//! # The shape of a vector
//!
//! Every `input` has `ends`: `"all"` for `\n`, `\r\n` and a lone `\r`, or
//! `"newline"` for `\n` and `\r\n` alone. Without `ends`, every line end
//! counts. Every `input` but a `decode/…` one has `text`. A unit is
//! `"byte"`, `"char"` or `"utf16"`. Lines and columns count from 1, and
//! offsets and ranges are in bytes from 0, a range as `[start, end]`.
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
//! - `measure/…`: `input` is `text` alone. `expect` is `{ "ok": { "bytes",
//!   "utf16", "chars", "graphemes" } }`: how long the whole text is in
//!   each measure, a grapheme being Unicode's extended grapheme cluster.
//!   An implementation also holds the text to each length, which it fits,
//!   and to one less, which it does not.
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
//!
//! An error is its kind: `past_end`, `inside_character`, `no_line` or
//! `no_column`; and of `decode/…`, `too_large`, `not_utf8`,
//! `lone_surrogate` or `odd_length`. Each of `decode/…` but `too_large`
//! names where it is, beside its kind: `at`, the byte of the bytes, its
//! mark counted, and `line`, the line the text read before it ends on.

#[cfg(test)]
mod runner {
    use lunarlight_lines::{Decoding, Ends, Error, Lines, Measure, Position, Unit, line_of, split};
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
        } else if case.starts_with("measure/") {
            Ok(measured(&input.text))
        } else if case.starts_with("decode/") {
            return decoded(input);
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
