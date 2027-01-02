//! `lunarlight_csv` reads any bytes, with any of its choices, without
//! stopping the process, and what it reads it writes back as itself.
//!
//! The first byte of the input chooses: a delimiter named or found,
//! Windows-1252 for what is not UTF-8, and limits that are the defaults or
//! small. The rest are the bytes.
//!
//! A table read is cut at one of the four delimiters, or at the one named;
//! written again with that delimiter it reads back as the same rows, each
//! cell with its guard taken off, and every cell's guard comes off as it
//! was put on. No cell is written as a spreadsheet would run it: a guarded
//! cell starts like a formula only where it is a plain decimal number. A
//! refusal is of the kind the bytes call for, its line and byte within
//! them.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_csv::{
    Delimiter, Error, Kind, Limits, Reading, SIGNS, Table, Writer, guarded, unguarded,
};

fuzz_target!(|data: &[u8]| {
    let Some((&choices, bytes)) = data.split_first() else {
        return;
    };
    let mut reading = Reading::new();
    let named = Delimiter::ALL.get(usize::from(choices & 7)).copied();
    if let Some(delimiter) = named {
        reading = reading.delimiter(delimiter);
    }
    if choices & 8 != 0 {
        reading = reading.windows_1252();
    }
    let limits = if choices & 16 != 0 {
        Limits::new()
            .bytes(64)
            .rows(4)
            .row_bytes(16)
            .cells(4)
            .file_cells(8)
            .cell_bytes(8)
    } else {
        Limits::new()
    };
    reading = reading.limits(limits);
    match reading.read(bytes) {
        Ok(table) => read(&table, named),
        Err(error) => refused(bytes, &limits, &error),
    }
});

/// Every promise a table read keeps.
fn read(table: &Table, named: Option<Delimiter>) {
    let delimiter = table.delimiter();
    if let Some(named) = named {
        assert_eq!(delimiter, named);
    }
    let mut line = 0;
    for row in table.rows() {
        assert!(row.line() > line, "rows start on lines in order");
        line = row.line();
        assert!(!row.cells().is_empty(), "a row has a cell");
        for cell in row.cells() {
            let written = guarded(cell);
            assert_eq!(unguarded(&written), cell.as_str());
            assert!(
                !runs(&written) || plain_number(&written),
                "{written:?} is written as a spreadsheet runs it"
            );
        }
    }
    let writer = Writer::new().delimiter(delimiter);
    let written: String = table
        .rows()
        .iter()
        .map(|row| writer.row(row.cells()))
        .collect();
    let all = Limits::new()
        .bytes(usize::MAX)
        .rows(usize::MAX)
        .row_bytes(usize::MAX)
        .cells(usize::MAX)
        .cell_bytes(usize::MAX);
    let again = Reading::new()
        .delimiter(delimiter)
        .limits(all)
        .text(&written)
        .expect("what is written reads back");
    let back: Vec<Vec<&str>> = again
        .rows()
        .iter()
        .map(|row| row.cells().iter().map(|cell| unguarded(cell)).collect())
        .collect();
    let read: Vec<Vec<&str>> = table
        .rows()
        .iter()
        .map(|row| row.cells().iter().map(String::as_str).collect())
        .collect();
    assert_eq!(back, read);
}

/// Whether a spreadsheet would run `cell` as a formula, as OWASP tells it:
/// it starts with a tab or a carriage return, or with a sign after spaces,
/// tabs and line ends. Written here apart from the crate, as what its guard
/// is held to.
fn runs(cell: &str) -> bool {
    cell.starts_with(['\t', '\r'])
        || cell
            .trim_start_matches([' ', '\t', '\r', '\n'])
            .starts_with(SIGNS)
}

/// Whether `cell` is a plain decimal number and nothing else, which a
/// spreadsheet reads as a number: an optional sign, digits, and optionally
/// one decimal sign, a point or a comma, and digits.
fn plain_number(cell: &str) -> bool {
    let unsigned = cell.strip_prefix(['+', '-']).unwrap_or(cell);
    let mut parts = unsigned.splitn(2, ['.', ',']);
    let digits = |part: Option<&str>| {
        part.is_some_and(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_digit()))
    };
    digits(parts.next()) && parts.next().is_none_or(|fraction| digits(Some(fraction)))
}

/// Every promise a refusal of `bytes` keeps.
fn refused(bytes: &[u8], limits: &Limits, error: &Error) {
    match error.reason() {
        Kind::TooLarge { most } => {
            assert_eq!(most, limits.most_bytes());
            assert!(bytes.len() > most);
        }
        Kind::NotText => {
            let at = error.at();
            assert!(at < bytes.len(), "{at} is past {} bytes", bytes.len());
        }
        Kind::TooManyRows { most } => assert_eq!(most, limits.most_rows()),
        Kind::RowTooLong { most } => assert_eq!(most, limits.most_row_bytes()),
        Kind::CellTooLong { most } => assert_eq!(most, limits.most_cell_bytes()),
        Kind::TooManyCells { most } => assert_eq!(most, limits.most_cells()),
        Kind::TooManyFileCells { most } => assert_eq!(most, limits.most_file_cells()),
        Kind::Unclosed => {}
        kind => panic!("{} is no refusal of a reading", kind.name()),
    }
    // Every refusal is at a byte of the file, on a line no further than
    // its line ends: a row starts within the file, and a file too large is
    // refused at the limit, which is within it.
    assert!(
        error.at() <= bytes.len(),
        "{} is past {} bytes",
        error.at(),
        bytes.len()
    );
    let ends = bytes.iter().filter(|byte| **byte == b'\n').count();
    assert!(
        error.line() >= 1 && error.line() <= ends.saturating_add(1),
        "line {}",
        error.line()
    );
}
