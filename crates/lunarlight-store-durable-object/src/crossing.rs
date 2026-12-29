//! What crosses between a Worker and the object it reaches, as JavaScript's
//! values: a call to an object carries those alone.
//!
//! The Worker sends an array of statements, each an object of its `sql`, its
//! `params` and what it `answers` with, `rows` or `changes`. The object sends
//! back an object of its `answers`, each of the `names` of its columns, its
//! `rows` and the count of rows it `changed`; or, where there are none, of
//! which side it `failed` on, the `reason` and what the storage `said`: its
//! `message`, and the `column` it would not read, by its `index`, its `name`,
//! what it `held` and the `type` it held. A value is as a binding takes it:
//! `null`, a number, a string or bytes.
//!
//! The two sides may run two versions of this crate, so a change here keeps
//! to what the crate's own docs allow, and `tests/crossed.mjs` holds the
//! messages it is tried against.

use js_sys::{Array, Object};
use lunarlight_store::{Answer, Answers, Column, Said, Statement, StoreError, Value};
use lunarlight_store_js::{bound, integer, member, number, read};
use wasm_bindgen::JsValue;

use crate::wire::{failed_named, held_named, typed};

/// Why a Worker reads no answer of what the object sent back.
const NO_ANSWER: &str = "the object answered what is no answer to the transaction";

/// An object of `entries`. JavaScript makes one of any entries, and where it
/// would not, the other side reads `undefined`, which is no answer.
fn object(entries: Vec<(&str, JsValue)>) -> JsValue {
    let pairs: Array = entries
        .into_iter()
        .map(|(name, value)| Array::of2(&name.into(), &value))
        .collect();
    Object::from_entries(&pairs).map_or(JsValue::UNDEFINED, Into::into)
}

/// `statements`, as they cross to the object.
///
/// # Errors
///
/// Where a statement holds an integer that JavaScript rounds.
pub(crate) fn asked(statements: &[Statement]) -> Result<Array, StoreError> {
    let asked = (1..).zip(statements).map(|(place, statement)| {
        let params = bound(&statement.params).map_err(|error| error.at_statement(place))?;
        Ok(object(vec![
            ("sql", statement.sql.as_str().into()),
            ("params", params.into()),
            ("answers", statement.answers.name().into()),
        ]))
    });
    asked.collect()
}

/// The statements that `asked` holds, as they crossed.
///
/// # Errors
///
/// Where it holds what is no statement.
pub(crate) fn statements(asked: &JsValue) -> Result<Vec<Statement>, StoreError> {
    if !Array::is_array(asked) {
        return Err(StoreError::refused(
            "the object was asked what is no transaction",
        ));
    }
    let statements = (1..).zip(Array::from(asked)).map(|(place, one)| {
        let sql = member(&one, "sql").as_string();
        let answers = member(&one, "answers").as_string();
        let answers = answers.as_deref().and_then(Answers::named);
        let params = member(&one, "params");
        let (Some(sql), Some(answers), true) = (sql, answers, Array::is_array(&params)) else {
            let refused = StoreError::refused("the object was asked what is no statement");
            return Err(refused.at_statement(place));
        };
        let params = Array::from(&params).into_iter().enumerate();
        let params = params.map(|(index, value)| read(&value, index, ""));
        let params: Result<_, StoreError> = params.collect();
        let params = params.map_err(|error| error.at_statement(place))?;
        Ok(Statement {
            sql,
            params,
            answers,
        })
    });
    statements.collect()
}

/// What the object sends back of `answered`: its answers, or the error in its
/// parts.
pub(crate) fn reply(answered: Result<Vec<Answer>, StoreError>) -> JsValue {
    let answers = answered.and_then(|answers| {
        let answers = answers.iter().map(|answer| {
            let rows = answer.rows.iter().map(|row| bound(row));
            let rows = rows.collect::<Result<Array, _>>()?;
            let changed = number(i64::try_from(answer.changed).unwrap_or(i64::MAX))?;
            let names = answer.names.iter().map(|name| JsValue::from(name.as_str()));
            Ok(object(vec![
                ("names", names.collect::<Array>().into()),
                ("rows", rows.into()),
                ("changed", changed.into()),
            ]))
        });
        answers.collect::<Result<Array, _>>()
    });
    match answers {
        Ok(answers) => object(vec![("answers", answers.into())]),
        Err(error) => failure(&error),
    }
}

/// `error`, in its parts.
fn failure(error: &StoreError) -> JsValue {
    let mut entries = vec![
        ("failed", error.failed().name().into()),
        ("reason", error.reason().into()),
    ];
    if let Some(said) = error.said() {
        let mut told = vec![("message", said.message().expose().as_str().into())];
        if let Some(column) = said.column() {
            let index = u32::try_from(column.index).map_or(JsValue::UNDEFINED, JsValue::from);
            let typed = typed(&column.held).map_or(JsValue::UNDEFINED, JsValue::from);
            let column = object(vec![
                ("index", index),
                ("name", column.name.as_str().into()),
                ("held", column.held.name().into()),
                ("type", typed),
            ]);
            told.push(("column", column));
        }
        entries.push(("said", object(told)));
    }
    object(entries)
}

/// What each of `statements` answered, of what the object sent back.
///
/// # Errors
///
/// The error the object sent back in its parts, or, where it sent back
/// neither answers nor an error, one of a store that could not be reached.
pub(crate) fn replied(
    reply: &JsValue,
    statements: &[Statement],
) -> Result<Vec<Answer>, StoreError> {
    let answers = member(reply, "answers");
    if !Array::is_array(&answers) {
        return Err(match member(reply, "failed").as_string() {
            Some(failed) => error(&failed, reply),
            None => StoreError::unavailable(NO_ANSWER),
        });
    }
    let answers: Vec<JsValue> = Array::from(&answers).iter().collect();
    if answers.len() != statements.len() {
        return Err(StoreError::unavailable(NO_ANSWER));
    }
    let answered =
        statements
            .iter()
            .zip(answers)
            .map(|(statement, answer)| match statement.answers {
                Answers::Rows => {
                    let names = names(&member(&answer, "names"))?;
                    rows(&member(&answer, "rows")).map(|rows| Answer::named(names, rows))
                }
                Answers::Changes => {
                    let changed = member(&answer, "changed").as_f64();
                    let changed = changed.and_then(|changed| integer(changed, 0, "").ok());
                    // SQLite counts no fewer than none, so a count below is
                    // no count.
                    let changed = changed.and_then(|changed| u64::try_from(changed).ok());
                    let changed = changed.ok_or_else(|| StoreError::unavailable(NO_ANSWER))?;
                    Ok(Answer::changed(changed))
                }
            });
    answered.collect()
}

/// The names of an answer's columns, as they crossed: none where the object
/// told none, as one of commit c4559d4ba tells none. Its transaction is kept
/// by the time its answer is read, so the answer is read without them.
fn names(names: &JsValue) -> Result<Vec<String>, StoreError> {
    if names.is_undefined() {
        return Ok(Vec::new());
    }
    if !Array::is_array(names) {
        return Err(StoreError::unavailable(NO_ANSWER));
    }
    let names = Array::from(names).into_iter().map(|name| {
        let name = name.as_string();
        name.ok_or_else(|| StoreError::unavailable(NO_ANSWER))
    });
    names.collect()
}

/// The rows of an answer, as they crossed.
fn rows(rows: &JsValue) -> Result<Vec<Vec<Value>>, StoreError> {
    if !Array::is_array(rows) {
        return Err(StoreError::unavailable(NO_ANSWER));
    }
    let rows = Array::from(rows).into_iter().map(|row| {
        if !Array::is_array(&row) {
            return Err(StoreError::unavailable(NO_ANSWER));
        }
        let values = Array::from(&row).into_iter().enumerate();
        values
            .map(|(index, value)| read(&value, index, ""))
            .collect()
    });
    rows.collect()
}

/// The error that failed on the side named `failed`, made again of its parts
/// in `reply`. What the storage said of a column whose kind this side does
/// not know of keeps its message and not the column.
fn error(failed: &str, reply: &JsValue) -> StoreError {
    let reason = member(reply, "reason").as_string().unwrap_or_default();
    let error = StoreError::new(failed_named(failed), reason);
    let said = member(reply, "said");
    let Some(message) = member(&said, "message").as_string() else {
        return error;
    };
    let column = member(&said, "column");
    let index = member(&column, "index").as_f64();
    let index = index.and_then(|index| integer(index, 0, "").ok());
    let index = index.and_then(|index| usize::try_from(index).ok());
    let name = member(&column, "name").as_string();
    let held = member(&column, "held").as_string().unwrap_or_default();
    let held = held_named(&held, member(&column, "type").as_string());
    let said = Said::new(message);
    error.with_said(match (index, name, held) {
        (Some(index), Some(name), Some(held)) => said.with_column(Column { index, name, held }),
        _ => said,
    })
}
