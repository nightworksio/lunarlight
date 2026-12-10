//! The shared vectors of `vectors/csv/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is its first directory.
//!
//! - `read/…`: `input` holds the file as `text`, text already read, or as
//!   `hex`, its bytes, and may hold `delimiter`, the one character every row
//!   is cut at, where none is found; `windows_1252`, `true` for bytes that
//!   are not UTF-8 read as Windows-1252; and `limits`, any of `bytes`,
//!   `rows`, `row_bytes`, `cells`, `file_cells` and `cell_bytes`, each the
//!   most read, the rest their defaults. `expect` is `{ "ok": { "delimiter", "encoding",
//!   "marked", "rows" } }`: the delimiter cut at, the encoding read in as
//!   WHATWG names it (`utf-8`, `utf-16le`, `utf-16be` or `windows-1252`),
//!   whether a byte order mark was left out, and every row as `{ "line",
//!   "cells" }`.
//! - `write/…`: `input` holds `rows`, a list of rows of cells, and may hold
//!   `delimiter`, `,` unless it says `;`, a tab or `|`. `expect` is
//!   `{ "ok": <text> }`, every row written one after another.
//! - `guard/…`: `input` holds `cell`. `expect` is `{ "ok": { "guarded",
//!   "unguarded" } }`: the cell as it is written, and the cell as a reader
//!   takes the guard off it when it is found in a file. An implementation
//!   also takes the guard off what it guarded and finds the cell again.
//!
//! An error is its kind: `too_large`, `not_text`, `unclosed`,
//! `too_many_rows`, `row_too_long`, `too_many_cells`, `too_many_file_cells`
//! or `cell_too_long`. Each but `too_large`, `too_many_rows` and
//! `too_many_file_cells` names `line` beside it, the line its row
//! starts on or its byte is on, and `not_text` names `at` too, the byte of
//! the file, its byte order mark counted.

#[cfg(test)]
mod runner {
    use lunarlight_csv::{Delimiter, Limits, Reading, Writer, guarded, unguarded};
    use lunarlight_testkit::vectors::{Vector, unhex};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// What a vector reads: the fields each kind of case uses.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        text: Option<String>,
        hex: Option<String>,
        delimiter: Option<char>,
        #[serde(default)]
        windows_1252: bool,
        limits: Option<Bounds>,
        rows: Option<Vec<Vec<String>>>,
        cell: Option<String>,
    }

    /// The limits a vector sets, each its default where it sets none.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: Option<usize>,
        rows: Option<usize>,
        row_bytes: Option<usize>,
        cells: Option<usize>,
        file_cells: Option<usize>,
        cell_bytes: Option<usize>,
    }

    impl Bounds {
        fn limits(&self) -> Limits {
            let mut limits = Limits::new();
            if let Some(bytes) = self.bytes {
                limits = limits.bytes(bytes);
            }
            if let Some(rows) = self.rows {
                limits = limits.rows(rows);
            }
            if let Some(bytes) = self.row_bytes {
                limits = limits.row_bytes(bytes);
            }
            if let Some(cells) = self.cells {
                limits = limits.cells(cells);
            }
            if let Some(cells) = self.file_cells {
                limits = limits.file_cells(cells);
            }
            if let Some(bytes) = self.cell_bytes {
                limits = limits.cell_bytes(bytes);
            }
            limits
        }
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, input: &Input) -> Json {
        if case.starts_with("read/") {
            read(input)
        } else if case.starts_with("write/") {
            write(input)
        } else if case.starts_with("guard/") {
            guard(input)
        } else {
            panic!("{case} is no kind of case this runner knows");
        }
    }

    /// The table the vector's file is read into, or why it is not.
    fn read(input: &Input) -> Json {
        let mut reading = Reading::new();
        if let Some(delimiter) = input.delimiter {
            reading = reading.delimiter(delimiter_of(delimiter));
        }
        if input.windows_1252 {
            reading = reading.windows_1252();
        }
        if let Some(bounds) = &input.limits {
            reading = reading.limits(bounds.limits());
        }
        let answered = match (&input.text, &input.hex) {
            (Some(text), None) => reading.text(text),
            (None, Some(hex)) => reading.read(&unhex(hex).expect("the bytes are hex")),
            _ => panic!("the vector holds its file as text or as hex"),
        };
        match answered {
            Ok(table) => {
                let rows = table
                    .rows()
                    .iter()
                    .map(|row| json!({ "line": row.line(), "cells": row.cells() }));
                json!({ "ok": {
                    "delimiter": table.delimiter().char().to_string(),
                    "encoding": table.encoding().name(),
                    "marked": table.marked(),
                    "rows": rows.collect::<Vec<_>>(),
                } })
            }
            Err(error) => {
                let mut refused = json!({ "error": error.kind() });
                if let Some(line) = error.line() {
                    refused["line"] = json!(line);
                }
                if let Some(at) = error.at() {
                    refused["at"] = json!(at);
                }
                refused
            }
        }
    }

    /// The vector's rows, written.
    fn write(input: &Input) -> Json {
        let writer =
            Writer::new().delimiter(input.delimiter.map_or(Delimiter::Comma, delimiter_of));
        let rows = input.rows.as_ref().expect("the vector names its rows");
        let written: String = rows.iter().map(|row| writer.row(row)).collect();
        json!({ "ok": written })
    }

    /// The delimiter `character` is.
    fn delimiter_of(character: char) -> Delimiter {
        Delimiter::ALL
            .into_iter()
            .find(|delimiter| delimiter.char() == character)
            .unwrap_or_else(|| panic!("{character:?} is no delimiter"))
    }

    /// The vector's cell guarded, and unguarded as a reader finds it.
    fn guard(input: &Input) -> Json {
        let cell = input.cell.as_deref().expect("the vector names its cell");
        let written = guarded(cell);
        assert_eq!(unguarded(&written), cell, "the guard comes off again");
        json!({ "ok": { "guarded": written, "unguarded": unguarded(cell) } })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/csv"),
            "csv",
            |vector: Vector<Input>| {
                let answer = answer(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
