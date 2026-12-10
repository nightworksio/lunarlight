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
//! was put on. A refusal is of the kind the bytes call for, its line and
//! byte within them.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_csv::{
    DELIMITERS, Delimiter, Error, Kind, Limits, Reading, Table, Writer, guarded, unguarded,
};

fuzz_target!(|data: &[u8]| {
    let Some((&choices, bytes)) = data.split_first() else {
        return;
    };
    let mut reading = Reading::new();
    let named = DELIMITERS.get(usize::from(choices & 7)).copied();
    if let Some(delimiter) = named {
        reading = reading.delimiter(delimiter);
    }
    if choices & 8 != 0 {
        reading = reading.windows_1252();
    }
    let limits = if choices & 16 != 0 {
        Limits::new().bytes(64).rows(4).row_bytes(16).cell_bytes(8)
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
fn read(table: &Table, named: Option<char>) {
    let delimiter = table.delimiter();
    match named {
        Some(named) => assert_eq!(delimiter, named),
        None => assert!(DELIMITERS.contains(&delimiter), "{delimiter:?} is found"),
    }
    let mut line = 0;
    for row in table.rows() {
        assert!(row.line() > line, "rows start on lines in order");
        line = row.line();
        assert!(!row.cells().is_empty(), "a row has a cell");
        for cell in row.cells() {
            assert_eq!(unguarded(&guarded(cell)), cell.as_str());
        }
    }
    let writer = Writer::new().delimiter(match delimiter {
        ';' => Delimiter::Semicolon,
        '\t' => Delimiter::Tab,
        '|' => Delimiter::Pipe,
        _ => Delimiter::Comma,
    });
    let written: String = table
        .rows()
        .iter()
        .map(|row| writer.row(row.cells()))
        .collect();
    let all = Limits::new()
        .bytes(usize::MAX)
        .rows(usize::MAX)
        .row_bytes(usize::MAX)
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

/// Every promise a refusal of `bytes` keeps.
fn refused(bytes: &[u8], limits: &Limits, error: &Error) {
    match error.reason() {
        Kind::TooLarge { most } => {
            assert_eq!(most, limits.most_bytes());
            assert!(bytes.len() > most);
        }
        Kind::NotText => {
            let at = error.at().expect("a byte that is not text has a place");
            assert!(at < bytes.len(), "{at} is past {} bytes", bytes.len());
        }
        Kind::TooManyRows { most } => assert_eq!(most, limits.most_rows()),
        Kind::RowTooLong { most } => assert_eq!(most, limits.most_row_bytes()),
        Kind::CellTooLong { most } => assert_eq!(most, limits.most_cell_bytes()),
        Kind::Unclosed => {}
        kind => panic!("{} is no refusal of a reading", kind.name()),
    }
    if !matches!(
        error.reason(),
        Kind::TooLarge { .. } | Kind::TooManyRows { .. }
    ) {
        assert!(error.line().is_some_and(|line| line >= 1));
    }
}
