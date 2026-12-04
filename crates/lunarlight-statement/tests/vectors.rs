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
//!   "format": "mt940",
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
//! # Why the vectors are listed here
//!
//! A core crate reads no directory (the workspace bans it, tests
//! included), so each vector is compiled in by name. A vector added to
//! `vectors/statement/` is added to the list below in the same change.

use lunarlight_statement::{Ceilings, Error, Options, Statement, mt940};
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
    assert_eq!(format, "mt940", "no reader for the format");
    mt940::read(bytes, options)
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

/// Runs one vector: `case` is its path below `vectors/statement/`, `text`
/// the vector, and `file` and `bytes` the input file it must name.
fn run(case: &str, text: &str, file: &str, bytes: &[u8]) -> Result<(), serde_json::Error> {
    let vector: Vector = serde_json::from_str(text)?;
    assert_eq!(vector.component, "statement");
    assert_eq!(vector.case, case);
    let directory = case.rsplit_once('/').map_or("", |(directory, _)| directory);
    let named = format!("{directory}/{}", vector.input.file);
    assert_eq!(named, file, "{case} reads another file");
    let answer = answer(&vector.input, bytes);
    let shown = serde_json::to_string_pretty(&answer)?;
    assert!(
        answer == vector.expect,
        "{case} answers\n<<<{case}\n{shown}\n>>>"
    );
    Ok(())
}

/// One test per vector: its name, its case, and the file it reads.
macro_rules! vectors {
    ($($test:ident: $case:literal reads $file:literal;)*) => {$(
        #[test]
        fn $test() -> Result<(), serde_json::Error> {
            run(
                $case,
                include_str!(concat!("../../../vectors/statement/", $case, ".json")),
                $file,
                include_bytes!(concat!("../../../vectors/statement/", $file)),
            )
        }
    )*};
}

vectors! {
    mt940_amount_with_three_decimals: "mt940/amount-with-three-decimals" reads "mt940/amount-with-three-decimals.mt940";
    mt940_balanced: "mt940/balanced" reads "mt940/swift-envelope.mt940";
    mt940_century: "mt940/century" reads "mt940/century.mt940";
    mt940_closing_unreadable: "mt940/closing-unreadable" reads "mt940/closing-unreadable.mt940";
    mt940_closing_unreadable_is_unchecked: "mt940/closing-unreadable-is-unchecked" reads "mt940/closing-unreadable.mt940";
    mt940_entry_before_account: "mt940/entry-before-account" reads "mt940/entry-before-account.mt940";
    mt940_line_without_direction: "mt940/line-without-direction" reads "mt940/line-without-direction.mt940";
    mt940_no_such_day: "mt940/no-such-day" reads "mt940/no-such-day.mt940";
    mt940_not_mt940: "mt940/not-mt940" reads "mt940/not-mt940.mt940";
    mt940_opening_unreadable: "mt940/opening-unreadable" reads "mt940/opening-unreadable.mt940";
    mt940_paged: "mt940/paged" reads "mt940/paged.mt940";
    mt940_structured_narrative: "mt940/structured-narrative" reads "mt940/structured-narrative.mt940";
    mt940_swift_envelope: "mt940/swift-envelope" reads "mt940/swift-envelope.mt940";
    mt940_too_large: "mt940/too-large" reads "mt940/unbalanced.mt940";
    mt940_too_many_entries: "mt940/too-many-entries" reads "mt940/unbalanced.mt940";
    mt940_unbalanced: "mt940/unbalanced" reads "mt940/unbalanced.mt940";
    mt940_windows_1252: "mt940/windows-1252" reads "mt940/windows-1252.mt940";
    mt940_year_turn_and_reversals: "mt940/year-turn-and-reversals" reads "mt940/year-turn-and-reversals.mt940";
}
