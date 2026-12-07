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
//! { "op": "detect" | "read" | "check" | "options",
//!   "format": "camt052" | "camt053" | "camt054" | "mt940" | "coda"
//!           | "paypal-csv" | "asn-csv" | "ing-nl-csv" | "n26-csv"
//!           | "revolut-csv",
//!   "file": "paged.mt940",
//!   "year": 2026,
//!   "ceilings": { "bytes": 64, "line": …, "lines": …, "field": …,
//!                 "entries": …, "depth": … } }
//! ```
//!
//! `file` is relative to the vector's own directory, and its bytes are the
//! input as they are, line endings and encoding included. `year` is the
//! year the file is read in, which settles a two-digit year. `ceilings` may
//! be left out, and names only the ceilings a case lowers. `format` may be
//! left out of a `read` or a `check`, and the file is then read as the
//! format it is detected to be.
//!
//! `options` asks about the options alone and takes no `file`: `expect` is
//! `{ "ok": "<message>" }`, the message a year, a ceiling or a format is
//! refused with, a name there is not quoted as Rust's `{:?}` writes a
//! string, or `{ "ok": null }` where the options are taken. Its `year` may be
//! one no reader reads in, and its `ceilings` may name any ceiling with any
//! value, so that each refusal can be asked about. They are taken as
//! `Options::in_given_year` and `Ceilings::limit` take what a binding is
//! handed.
//!
//! For `detect`, which takes only `file`, `expect` is `{ "ok": "<format>" }`
//! or `{ "ok": null }` for a file of no format.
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
//! Besides its own answer, every file a `read` vector reads without an
//! error has to be detected as the format the vector names.
//!
//! # How the vectors are read
//!
//! `vectors/statement/` is read whole when the test runs, through
//! `lunarlight-testkit`, since a core crate reads no directory itself. Every
//! `.json` under it is run, so a vector cannot be added and never read, and
//! every other file under it has to be the input of a vector, except
//! `README.md`, which says all of the above to the implementations in other
//! languages.

#[cfg(test)]
mod runner {
    use std::collections::BTreeSet;

    use std::collections::BTreeMap;

    use lunarlight_statement::{Ceilings, Error, Format, Options, Statement, detect};
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value, json};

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
        format: Option<String>,
        file: Option<String>,
        #[serde(default)]
        year: i64,
        #[serde(default)]
        ceilings: BTreeMap<String, Value>,
    }

    /// What is asked about the file.
    #[derive(Deserialize, Clone, Copy)]
    #[serde(rename_all = "snake_case")]
    enum Op {
        Detect,
        Read,
        Check,
        Options,
    }

    impl Input {
        /// The options the case reads its file with, or the message they
        /// are refused with.
        fn options(&self) -> Result<Options, String> {
            let mut options =
                Options::in_given_year(Some(self.year)).map_err(|refused| refused.to_string())?;
            for (name, limit) in &self.ceilings {
                let limit =
                    Ceilings::limit(limit.as_i64()).map_err(|refused| refused.to_string())?;
                options
                    .ceilings
                    .set(name, limit)
                    .map_err(|refused| refused.to_string())?;
            }
            Ok(options)
        }
    }

    /// What an `options` case answers: the message its options are refused
    /// with, or nothing where they are taken.
    fn refusal(input: &Input) -> Option<String> {
        let options = input.options().err();
        let format = input.format.as_deref().map(str::parse::<Format>);
        options.or_else(|| format?.err().map(|refused| refused.to_string()))
    }

    /// Reads `bytes` as the format a vector names, or as the format they
    /// are detected to be where it names none.
    fn read(
        format: Option<&str>,
        bytes: &[u8],
        options: &Options,
    ) -> Result<Vec<Statement>, Error> {
        let Some(name) = format else {
            return lunarlight_statement::read(bytes, options).map(|(_, statements)| statements);
        };
        let format = Format::named(name).unwrap_or_else(|| panic!("no format is named `{name}`"));
        let read = format.read(bytes, options)?;
        assert_eq!(
            detect(bytes),
            Some(format),
            "a file that reads as {name} is detected as it"
        );
        Ok(read)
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
        match input.op {
            Op::Detect => return json!({ "ok": detect(bytes) }),
            Op::Options => return json!({ "ok": refusal(input) }),
            Op::Read | Op::Check => {}
        }
        let options = input.options().unwrap();
        let statements = match read(input.format.as_deref(), bytes, &options) {
            Ok(statements) => statements,
            Err(error) => return json!({ "error": error.kind() }),
        };
        if matches!(input.op, Op::Read) {
            json!({ "ok": statements })
        } else {
            json!({ "ok": statements.iter().map(verdict).collect::<Vec<_>>() })
        }
    }

    /// Every file of `vectors/statement/`, by its path below it, read when
    /// the test runs.
    fn files() -> Vec<(String, Vec<u8>)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/statement");
        lunarlight_testkit::vectors::files(directory).unwrap()
    }

    /// The page that describes the vectors, which is no input of one.
    const GUIDE: &str = "README.md";

    #[test]
    fn every_vector_is_answered_and_every_file_is_the_input_of_one() {
        let files = files();
        let mut inputs = BTreeSet::new();
        let vectors = files.iter().filter_map(|(path, text)| {
            let case = path.strip_suffix(".json")?;
            Some((case, (case, text.as_slice())))
        });
        let ran = answer_every(vectors, |(case, text)| {
            let vector: Vector = serde_json::from_slice(text).unwrap();
            assert_eq!(vector.component, "statement");
            assert_eq!(vector.case, case);
            let Some(file) = &vector.input.file else {
                assert!(matches!(vector.input.op, Op::Options), "it names no file");
                return (vector.expect, answer(&vector.input, &[]));
            };
            assert!(!matches!(vector.input.op, Op::Options), "it names a file");
            let directory = case.rsplit_once('/').map_or("", |(directory, _)| directory);
            let named = format!("{directory}/{file}");
            let input = files.iter().find(|(path, _)| *path == named);
            let (_, bytes) = input.unwrap_or_else(|| panic!("it reads {named}, which is no file"));
            inputs.insert(named);
            (vector.expect, answer(&vector.input, bytes))
        })
        .unwrap();
        assert!(ran > 0, "vectors/statement holds no vector");
        let unread = files.iter().map(|(path, _)| path.as_str());
        let unread: Vec<&str> = unread
            .filter(|path| path.strip_suffix(".json").is_none() && *path != GUIDE)
            .filter(|path| !inputs.contains(*path))
            .collect();
        assert_eq!(unread, Vec::<&str>::new(), "files no vector reads");
    }
}
