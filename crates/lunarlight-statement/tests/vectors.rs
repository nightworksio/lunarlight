//! The shared vectors of `vectors/statement/`, run through this crate.
//!
//! A statement reader exists in each language a project is written in, and
//! a ledger fed by two of them must not see two answers. So each vector is
//! one file a bank could have exported and the exact model every
//! implementation reads from it (`vectors/README.md`). Every file is
//! written by hand for its case: no account, name, reference or amount in
//! them is anyone's.
//!
//! # The shape of a vector
//!
//! `input` names the file beside the vector and what is asked about it:
//!
//! ```text
//! { "op": "read" | "check",
//!   "format": "mt940" | "camt" | "coda" | "asn-csv" | "ing-nl-csv" | "n26-csv"
//!           | "revolut-csv" | "paypal-csv",
//!   "file": "paged.mt940",
//!   "year": 2026,
//!   "ceilings": { "bytes": 64, "line": …, "lines": …, "field": …,
//!                 "entries": …, "depth": … } }
//! ```
//!
//! `file` is relative to the vector's own directory, and its bytes are the
//! input as they are, line endings and encoding included. `year` is the
//! year the file is read in, which settles a two-digit year. `ceilings` may
//! be left out, and names only the ceilings a case lowers.
//!
//! For `read`, `expect` is `{ "ok": [ statement, … ] }`, every statement of
//! the file as the model serialises it, with every key present, or
//! `{ "error": "<kind>" }`.
//!
//! For `check`, `expect` is `{ "ok": [ verdict, … ] }`, one verdict per
//! statement of the file: `"balanced"`, `{ "unchecked": "<why>" }`, or
//! `{ "unbalanced": { "difference": { "minor": …, "currency": "…" } } }`.
//! A statement that does not add up is an answer of the check and not a
//! failure to read, and the difference is part of it, so it is held as a
//! value rather than as an error kind.
//!
//! # Why the vectors are built in
//!
//! A core crate reads no directory (the workspace bans it, tests
//! included), so `vectors/statement/` is compiled into the test, whole.
//! Every `.json` under it is run, so a vector cannot be added and never
//! read, and every other file under it has to be the input of a vector. A
//! file that is added while nothing else changes is seen at the next clean
//! build.

#[cfg(test)]
mod runner {
    use std::collections::BTreeSet;

    use include_dir::{Dir, DirEntry, include_dir};
    use lunarlight_statement::csv::{Named, Positional};
    use lunarlight_statement::{Ceilings, Error, Options, Statement, camt, coda, mt940, paypal};
    use serde::Deserialize;
    use serde_json::{Value, json};

    static VECTORS: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/statement");

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Input,
        expect: Value,
    }

    /// What a vector asks.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        op: Op,
        format: String,
        file: String,
        year: i16,
        #[serde(default)]
        ceilings: Lowered,
    }

    /// What is asked about the file.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "snake_case")]
    enum Op {
        Read,
        Check,
    }

    /// The ceilings a case lowers.
    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Lowered {
        bytes: Option<usize>,
        line: Option<usize>,
        lines: Option<usize>,
        field: Option<usize>,
        entries: Option<usize>,
        depth: Option<usize>,
    }

    impl Input {
        /// The options the case reads its file with.
        fn options(&self) -> Options {
            let usual = Ceilings::default();
            let ceilings = Ceilings {
                bytes: self.ceilings.bytes.unwrap_or(usual.bytes),
                line: self.ceilings.line.unwrap_or(usual.line),
                lines: self.ceilings.lines.unwrap_or(usual.lines),
                field: self.ceilings.field.unwrap_or(usual.field),
                entries: self.ceilings.entries.unwrap_or(usual.entries),
                depth: self.ceilings.depth.unwrap_or(usual.depth),
            };
            Options {
                ceilings,
                year: self.year,
            }
        }
    }

    /// Reads `bytes` as the format a vector names.
    fn read(format: &str, bytes: &[u8], options: &Options) -> Result<Vec<Statement>, Error> {
        match format {
            "mt940" => mt940::read(bytes, options),
            "camt" => camt::read(bytes, options),
            "coda" => coda::read(bytes, options),
            "asn-csv" => Positional::ASN.read(bytes, options),
            "ing-nl-csv" => Named::ING_NL.read(bytes, options),
            "n26-csv" => Named::N26.read(bytes, options),
            "revolut-csv" => Named::REVOLUT.read(bytes, options),
            "paypal-csv" => paypal::read(bytes, options),
            other => panic!("no reader for the format `{other}`"),
        }
    }

    /// The verdict of the self-check on `statement`, as a vector spells it.
    fn verdict(statement: &Statement) -> Value {
        match statement.check() {
            Ok(verdict) => json!(verdict),
            Err(unbalanced) => {
                assert_eq!(unbalanced.kind(), "unbalanced");
                json!({ "unbalanced": unbalanced })
            }
        }
    }

    /// The answer this crate gives a vector, in the shape of its `expect`.
    fn answer(input: &Input, bytes: &[u8]) -> Value {
        let statements = match read(&input.format, bytes, &input.options()) {
            Ok(statements) => statements,
            Err(error) => return json!({ "error": error.kind() }),
        };
        match input.op {
            Op::Read => json!({ "ok": statements }),
            Op::Check => json!({ "ok": statements.iter().map(verdict).collect::<Vec<_>>() }),
        }
    }

    /// Every file under `directory`, by its path below `vectors/statement/`.
    fn files(directory: &'static Dir) -> Vec<(String, &'static [u8])> {
        let entries = directory.entries().iter();
        let found = entries.flat_map(|entry| match entry {
            DirEntry::Dir(directory) => files(directory),
            DirEntry::File(file) => vec![(file.path().display().to_string(), file.contents())],
        });
        found.collect()
    }

    #[test]
    fn every_vector_is_answered_and_every_file_is_the_input_of_one() {
        let files = files(&VECTORS);
        let mut inputs = BTreeSet::new();
        let mut failed = Vec::new();
        let mut ran = 0;
        for (path, text) in &files {
            let Some(case) = path.strip_suffix(".json") else {
                continue;
            };
            let vector: Vector = serde_json::from_slice(text).unwrap();
            assert_eq!(vector.component, "statement", "{path}");
            assert_eq!(vector.case, case, "{path}");
            let directory = case.rsplit_once('/').map_or("", |(directory, _)| directory);
            let named = format!("{directory}/{}", vector.input.file);
            let input = files.iter().find(|(path, _)| *path == named);
            let (_, bytes) =
                input.unwrap_or_else(|| panic!("{path} reads {named}, which is no file"));
            inputs.insert(named);
            let answer = answer(&vector.input, bytes);
            if answer != vector.expect {
                let shown = serde_json::to_string_pretty(&answer).unwrap();
                failed.push(format!("{case} answers\n<<<{case}\n{shown}\n>>>"));
            }
            ran += 1;
        }
        assert!(failed.is_empty(), "{}", failed.join("\n"));
        assert!(ran > 0, "vectors/statement holds no vector");
        let unread = files.iter().map(|(path, _)| path.as_str());
        let unread: Vec<&str> = unread
            .filter(|path| path.strip_suffix(".json").is_none() && !inputs.contains(*path))
            .collect();
        assert_eq!(unread, Vec::<&str>::new(), "files no vector reads");
    }
}
