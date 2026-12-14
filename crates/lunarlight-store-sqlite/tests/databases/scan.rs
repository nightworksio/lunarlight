//! `scan` held to SQLite's own reading of a text. SQLite prepares a text
//! as `execute_batch` runs it: a statement, then the next from the tail its
//! prepare reported, and on to the end. Each statement it prepares is the
//! one `scan::statements` cuts at its place, with no more around it than
//! space, comments and the end that SQLite reads with it; and where SQLite
//! refuses a text, the statement `scan` cuts there is refused alone, for
//! the same reason.
//!
//! The cases are `scan`'s own, which its tests hold it to in each dialect,
//! over the tables they name.

use lunarlight_store::Dialect;
use lunarlight_store::scan::statements;
use rusqlite::fallible_iterator::FallibleIterator;
use rusqlite::{Batch, Connection};

/// `scan`'s cases: each text, what it is cut into, and the tables they name.
const CASES: &str = include_str!("../../../lunarlight-store/src/scan/cases.json");

/// What SQLite reads of a text: each statement it prepares, from where the
/// one before ended to its tail, with each parameter written as the NULL it
/// holds, and why it refused the rest, where it did.
struct Read {
    statements: Vec<String>,
    refused: Option<String>,
}

/// A database in memory that holds the tables the cases name.
fn database(schema: &[serde_json::Value]) -> Connection {
    let connection = Connection::open_in_memory().unwrap();
    for table in schema {
        connection.execute_batch(table.as_str().unwrap()).unwrap();
    }
    connection
}

/// SQLite's own words for why it refused a text, without the text, which
/// it quotes whole and which differs between a text and a part of it.
fn why(error: &rusqlite::Error) -> String {
    match error {
        rusqlite::Error::SqlInputError { msg, .. }
        | rusqlite::Error::SqliteFailure(_, Some(msg)) => msg.clone(),
        other => other.to_string(),
    }
}

/// What SQLite reads of `text`.
fn read(connection: &Connection, text: &str) -> Read {
    let mut prepared = Batch::new(connection, text);
    let mut statements = Vec::new();
    loop {
        match prepared.next() {
            Ok(Some(statement)) => statements.push(statement.expanded_sql().unwrap()),
            Ok(None) => {
                return Read {
                    statements,
                    refused: None,
                };
            }
            Err(error) => {
                return Read {
                    statements,
                    refused: Some(why(&error)),
                };
            }
        }
    }
}

/// `statement` prepared by itself: as SQLite holds it, or why it refuses
/// it, a second statement in it among the reasons.
fn alone(connection: &Connection, statement: &str) -> Result<String, String> {
    connection
        .prepare(statement)
        .map(|prepared| prepared.expanded_sql().unwrap())
        .map_err(|error| why(&error))
}

#[test]
fn each_case_of_sqlite_is_cut_where_sqlite_ends_each_statement() {
    let file: serde_json::Value = serde_json::from_str(CASES).unwrap();
    let schema = file["schema"].as_array().unwrap();
    let mut held = 0_usize;
    for group in file["groups"].as_array().unwrap() {
        if !group["dialects"]
            .as_array()
            .unwrap()
            .iter()
            .any(|dialect| dialect.as_str() == Some("sqlite"))
        {
            continue;
        }
        for case in group["cases"].as_array().unwrap() {
            let text = case["text"].as_str().unwrap();
            let connection = database(schema);
            let sqlite = read(&connection, text);
            let cut = statements(text, Dialect::Sqlite);
            assert_eq!(
                sqlite.refused.is_some(),
                case["sqlite_refuses"] == true,
                "{text}: SQLite refused it with {:?}",
                sqlite.refused,
            );
            assert!(
                cut.len() >= sqlite.statements.len(),
                "{text}: SQLite read {:?} where scan cut {cut:?}",
                sqlite.statements,
            );
            for (statement, prepared) in cut.iter().zip(&sqlite.statements) {
                let held_alone = alone(&connection, statement).unwrap_or_else(|why| {
                    panic!("{text}: SQLite refuses {statement:?} alone: {why}")
                });
                assert!(
                    prepared.contains(&held_alone),
                    "{text}: SQLite read {prepared:?} where scan cut {statement:?}",
                );
            }
            match sqlite.refused {
                None => assert_eq!(
                    cut.len(),
                    sqlite.statements.len(),
                    "{text}: SQLite read {:?} where scan cut {cut:?}",
                    sqlite.statements,
                ),
                // SQLite reads no further than what it refuses.
                Some(refused) => {
                    let there = cut[sqlite.statements.len()];
                    assert_eq!(alone(&connection, there), Err(refused), "{text}: {there:?}");
                }
            }
            held += 1;
        }
    }
    assert_ne!(held, 0, "the cases hold a text of SQLite's");
}
