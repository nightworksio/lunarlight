//! The shared vectors of `vectors/lines/`, run through this crate.
//!
//! # The shape of a vector
//!
//! Every `input` has `text`, and `ends`: `"all"` for `\n`, `\r\n` and a
//! lone `\r`, or `"newline"` for `\n` and `\r\n` alone. Without `ends`,
//! every line end counts. A unit is `"byte"`, `"char"` or `"utf16"`. Lines
//! and columns count from 1, and offsets and ranges are in bytes from 0, a
//! range as `[start, end]`.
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
//!
//! An error is its kind: `past_end`, `inside_character`, `no_line` or
//! `no_column`.

#[cfg(test)]
mod embedded {
    //! `vectors/lines/`, as it was when the test was built.

    use include_dir::{Dir, DirEntry, include_dir};

    static DIRECTORY: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/lines");

    /// Every `.json` file under `directory`, as its case and its text.
    fn files(directory: &'static Dir) -> Vec<(String, &'static str)> {
        directory
            .entries()
            .iter()
            .flat_map(|entry| match entry {
                DirEntry::Dir(directory) => files(directory),
                DirEntry::File(file) => vec![(
                    file.path().with_extension("").display().to_string(),
                    file.contents_utf8().unwrap(),
                )],
            })
            .collect()
    }

    /// Every vector of `vectors/lines/`.
    pub(crate) fn vectors() -> Vec<(String, &'static str)> {
        files(&DIRECTORY)
    }
}

#[cfg(test)]
mod runner {
    use lunarlight_lines::{Ends, Error, Lines, Position, Unit, line_of, split};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::embedded;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Input,
        expect: Json,
    }

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: String,
        #[serde(default)]
        ends: Ending,
        offset: Option<usize>,
        line: Option<usize>,
        column: Option<usize>,
        unit: Option<Counted>,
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
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        match answered {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.name() }),
        }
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
        let vectors = embedded::vectors();
        assert!(!vectors.is_empty(), "vectors/lines/ holds no vector");
        let mut wrong = Vec::new();
        for (path, text) in vectors {
            let vector: Vector =
                serde_json::from_str(text).unwrap_or_else(|error| panic!("{path}: {error}"));
            assert_eq!(vector.component, "lines", "{path}");
            assert_eq!(vector.case, path, "{path}");
            let answer = answer(&vector.case, &vector.input);
            if answer != vector.expect {
                wrong.push(format!(
                    "{path}:\n  expected {}\n  answered {}",
                    vector.expect, answer
                ));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
