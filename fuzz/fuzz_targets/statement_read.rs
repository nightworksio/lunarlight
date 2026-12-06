//! Every `lunarlight_statement` reader answers any bytes with statements or
//! an `Error`, and never stops the process: a file is untrusted.
//!
//! The first byte chooses the reader, from `Format::ALL` or the one that
//! detects the format first, the year the file is read in, and whether the
//! file is held to the default ceilings or to ceilings small enough for the
//! fuzzer to reach each of them. The rest is the file. Statements that are
//! read are checked against their balances, which counts every amount again.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_statement::{Ceilings, Format, Options, Statement, read};

/// Years around the edges of the fifty either side of now that a year in two
/// digits is read within.
const YEARS: [i16; 4] = [1970, 1999, 2026, 2050];

/// Ceilings a short input reaches.
const TIGHT: Ceilings = Ceilings {
    bytes: 2048,
    line: 80,
    lines: 24,
    field: 64,
    entries: 3,
    depth: 8,
};

fuzz_target!(|data: &[u8]| {
    let Some((&choice, bytes)) = data.split_first() else {
        return;
    };
    let options = Options {
        ceilings: if choice & 0x10 == 0 {
            Ceilings::default()
        } else {
            TIGHT
        },
        year: YEARS[usize::from(choice >> 5) % YEARS.len()],
    };
    let statements = match Format::ALL.get(usize::from(choice & 0x0f)) {
        Some(format) => format.read(bytes, &options),
        None => read(bytes, &options).map(|(_, statements)| statements),
    };
    match statements {
        Ok(statements) => statements.iter().for_each(checked),
        Err(error) => drop(error.to_string()),
    }
});

/// Checks `statement`, which may balance or not, and shows the answer.
fn checked(statement: &Statement) {
    match statement.check() {
        Ok(verdict) => drop(format!("{verdict:?}")),
        Err(unbalanced) => drop(unbalanced.to_string()),
    }
}
