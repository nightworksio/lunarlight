//! The bodies a remote database is asked and answers with, as JSON.
//!
//! A request is `{"statements":[{"name":…,"values":[…]}]}`, each statement
//! by its name in the catalog. An answer is
//! `{"answers":[{"names":[…],"rows":[[…]],"changed":"0"}]}`, one for each
//! statement, and a failure `{"error":{"kind":…,"reason":…}}`, with the
//! code SQL gives it, the code of SQLite's and the constraint where the
//! database named them. A value is `null`, `{"integer":"-7"}`,
//! `{"text":…}` or `{"bytes":…}` in standard base64.
//!
//! An integer and a count are written as decimal text, so a reader whose
//! numbers are doubles reads each exactly, and each has one spelling: a
//! `+`, a leading zero or a `-0` is no integer. An object holds the
//! members it is written with and no other, and none twice.
//!
//! It is public because it is the contract between the two halves, which
//! a client or a server in another language keeps to the same bytes:
//! `vectors/store/remote/` holds each writer and reader to it.

use lunarlight_encoding::{decode_base64, encode_base64};
use lunarlight_json::{
    Document, Limits, Node, Object, Options, Value as Json, parse_object, quote_into,
};

use super::{Bounds, Catalog};
use crate::error::{FailedKind, StoreError};
use crate::said::Said;
use crate::sql::{Answer, Answers, Statement, Value};

/// How deep a body is read: a value of a row of an answer is the deepest
/// thing either is written with, seven down.
const MOST_DEPTH: usize = 8;

/// The members an error is written with, where it has them.
const ERROR: [&str; 5] = ["kind", "reason", "sqlstate", "sqlite_code", "constraint"];

/// The body of a request for `statements`, each its name and its values.
#[must_use]
pub fn request<'s>(statements: impl IntoIterator<Item = (&'s str, &'s [Value])>) -> String {
    let mut out = String::from("{\"statements\":[");
    for (place, (name, values)) in statements.into_iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        out.push_str("{\"name\":");
        quote_into(&mut out, name);
        out.push_str(",\"values\":");
        values_into(&mut out, values);
        out.push('}');
    }
    out.push_str("]}");
    out
}

/// The body of an answer of `answers`.
#[must_use]
pub fn answers(answers: &[Answer]) -> String {
    let mut out = String::from("{\"answers\":[");
    for (place, answer) in answers.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        out.push_str("{\"names\":[");
        for (place, name) in answer.names.iter().enumerate() {
            if place > 0 {
                out.push(',');
            }
            quote_into(&mut out, name);
        }
        out.push_str("],\"rows\":[");
        for (place, row) in answer.rows.iter().enumerate() {
            if place > 0 {
                out.push(',');
            }
            values_into(&mut out, row);
        }
        out.push_str("],\"changed\":\"");
        out.push_str(&answer.changed.to_string());
        out.push_str("\"}");
    }
    out.push_str("]}");
    out
}

/// The body of `error`: its kind and its reason, which quotes no value,
/// and the codes and the constraint of what the database said, which are
/// about the statement and the table alone. What the database wrote, which
/// may quote a value, stays on the host that holds it.
#[must_use]
pub fn error(error: &StoreError) -> String {
    let mut out = String::from("{\"error\":{\"kind\":");
    quote_into(&mut out, error.kind());
    out.push_str(",\"reason\":");
    quote_into(&mut out, error.reason());
    if let Some(said) = error.said() {
        let code = said.sqlite_code().map(|code| code.to_string());
        let named = [
            ("sqlstate", said.sqlstate()),
            ("sqlite_code", code.as_deref()),
            ("constraint", said.constraint()),
        ];
        for (name, text) in named {
            if let Some(text) = text {
                out.push_str(",\"");
                out.push_str(name);
                out.push_str("\":");
                quote_into(&mut out, text);
            }
        }
    }
    out.push_str("}}");
    out
}

fn values_into(out: &mut String, values: &[Value]) {
    out.push('[');
    for (place, value) in values.iter().enumerate() {
        if place > 0 {
            out.push(',');
        }
        match value {
            Value::Null => out.push_str("null"),
            Value::Integer(integer) => {
                out.push_str("{\"integer\":\"");
                out.push_str(&integer.to_string());
                out.push_str("\"}");
            }
            Value::Text(text) => {
                out.push_str("{\"text\":");
                quote_into(out, text);
                out.push('}');
            }
            Value::Bytes(bytes) => {
                out.push_str("{\"bytes\":\"");
                out.push_str(&encode_base64(bytes));
                out.push_str("\"}");
            }
        }
    }
    out.push(']');
}

/// The statements a request's `body` asks for, each the text `catalog`
/// holds under its name, with the values the request binds to it.
///
/// # Errors
///
/// Refused where the body is not a request within `bounds`, names a
/// statement the catalog does not hold, or hands one another number of
/// values than it names parameters.
pub fn read_request(
    body: &[u8],
    catalog: &Catalog,
    bounds: &Bounds,
) -> Result<Vec<Statement>, StoreError> {
    let unread = |why: &str| StoreError::refused(format!("the request is {why}"));
    let document = document(body, bounds.most_request_bytes())
        .map_err(|error| unread(&format!("no JSON the remote database reads: {error}")))?;
    let malformed = || unread("not written as a remote database's request is");
    let [statements] = exactly(&document.root(), ["statements"]).ok_or_else(malformed)?;
    let Json::Array(statements) = statements.value() else {
        return Err(malformed());
    };
    if statements.is_empty() {
        return Err(unread("of no statement"));
    }
    if statements.len() > bounds.most_statements() {
        return Err(unread("of more statements than a transaction holds"));
    }
    let mut read = Vec::with_capacity(statements.len());
    for (place, statement) in statements.items().enumerate() {
        let place = place.saturating_add(1);
        let refused = |why: &str| StoreError::refused(why).at_statement(place);
        let malformed = || refused("it is not written as a remote database's statement is");
        let [name, values] = exactly(&statement, ["name", "values"]).ok_or_else(malformed)?;
        let name = name.as_str().ok_or_else(malformed)?;
        let allowed = catalog
            .named(name)
            .ok_or_else(|| refused("no statement of its name is allowed"))?;
        let Json::Array(values) = values.value() else {
            return Err(malformed());
        };
        if values.len() > bounds.most_values() {
            return Err(refused("it is handed more values than a statement is"));
        }
        if values.len() != allowed.parameters {
            return Err(refused(&format!(
                "it is handed {} values for its {} parameters",
                values.len(),
                allowed.parameters
            )));
        }
        let params = values
            .items()
            .map(|value| self::value(&value))
            .collect::<Option<Vec<Value>>>()
            .ok_or_else(|| refused("a value is not written as a remote database's value is"))?;
        read.push(Statement {
            sql: allowed.sql.clone(),
            params,
            answers: allowed.answers,
        });
    }
    Ok(read)
}

/// The answers `body` gives, one to each statement `asked` describes, as
/// each was asked for; or nothing, where it is no answer to them within
/// `most` bytes.
#[must_use]
pub fn read_answers(body: &[u8], asked: &[Answers], most: usize) -> Option<Vec<Answer>> {
    let document = document(body, most).ok()?;
    let [answers] = exactly(&document.root(), ["answers"])?;
    let Json::Array(answers) = answers.value() else {
        return None;
    };
    if answers.len() != asked.len() {
        return None;
    }
    answers
        .items()
        .zip(asked)
        .map(|(answer, asked)| self::answer(&answer, *asked))
        .collect()
}

fn answer(node: &Node<'_>, asked: Answers) -> Option<Answer> {
    let [names, rows, changed] = exactly(node, ["names", "rows", "changed"])?;
    let names = items(&names)?
        .map(|name| name.as_str().map(str::to_owned))
        .collect::<Option<Vec<String>>>()?;
    let rows = items(&rows)?
        .map(|row| -> Option<Vec<Value>> {
            items(&row)?.map(|value| self::value(&value)).collect()
        })
        .collect::<Option<Vec<Vec<Value>>>>()?;
    let changed: u64 = whole(changed.as_str()?)?;
    match asked {
        Answers::Rows if changed == 0 => Some(Answer::named(names, rows)),
        Answers::Changes if names.is_empty() && rows.is_empty() => Some(Answer::changed(changed)),
        Answers::Rows | Answers::Changes => None,
    }
}

/// The error `body` says the remote database failed with, or nothing
/// where it says none within `most` bytes.
#[must_use]
pub fn read_error(body: &[u8], most: usize) -> Option<StoreError> {
    let document = document(body, most).ok()?;
    let [error] = exactly(&document.root(), ["error"])?;
    let Json::Object(error) = error.value() else {
        return None;
    };
    if !error.members().all(|member| ERROR.contains(&member.name())) {
        return None;
    }
    let text = |name| error.get(name).map(|node| node.as_str());
    let kind = kind(text("kind")??)?;
    let reason = text("reason")??;
    // A member that is there is text, and one that is not is nothing.
    let optional = |name| text(name).map_or(Some(None), |written| written.map(Some));
    let (sqlstate, code, constraint) = (
        optional("sqlstate")?,
        optional("sqlite_code")?,
        optional("constraint")?,
    );
    let code: Option<i32> = match code {
        Some(code) => Some(whole(code)?),
        None => None,
    };
    let failed = StoreError::new(kind, reason);
    if sqlstate.is_none() && code.is_none() && constraint.is_none() {
        return Some(failed);
    }
    let mut said = Said::new(reason);
    if let Some(sqlstate) = sqlstate {
        said = said.with_sqlstate(sqlstate);
    }
    if let Some(code) = code {
        said = said.with_sqlite_code(code);
    }
    if let Some(constraint) = constraint {
        said = said.with_constraint(constraint);
    }
    Some(failed.with_said(said))
}

/// The kind of failure `name` names.
fn kind(name: &str) -> Option<FailedKind> {
    [
        FailedKind::Unavailable,
        FailedKind::Refused,
        FailedKind::Unaddressed,
        FailedKind::Foreign,
        FailedKind::Standby,
    ]
    .into_iter()
    .find(|kind| kind.name() == name)
}

/// `body` read as one object, within `most` bytes and [`MOST_DEPTH`] deep, with
/// no member named twice.
fn document(body: &[u8], most: usize) -> Result<Document<'_>, lunarlight_json::Error> {
    let limits = Limits::new().bytes(most).depth(MOST_DEPTH);
    parse_object(body, &Options::new().limits(limits))
}

/// The values of the members of `node` named `names`, in their order,
/// where it is an object of those members and no other.
fn exactly<'a, const N: usize>(node: &Node<'a>, names: [&str; N]) -> Option<[Node<'a>; N]> {
    let Json::Object(object) = node.value() else {
        return None;
    };
    if object.len() != N {
        return None;
    }
    let found: Vec<Node<'a>> = names
        .into_iter()
        .map(|name| object.get(name))
        .collect::<Option<_>>()?;
    found.try_into().ok()
}

/// The items of `node`, where it is an array.
fn items<'a>(node: &Node<'a>) -> Option<impl Iterator<Item = Node<'a>> + use<'a>> {
    match node.value() {
        Json::Array(array) => Some(array.items()),
        _ => None,
    }
}

/// The value `node` writes, where it writes one as a request and an
/// answer do.
fn value(node: &Node<'_>) -> Option<Value> {
    let Json::Object(object) = node.value() else {
        return matches!(node.value(), Json::Null).then_some(Value::Null);
    };
    let member = one(object)?;
    let written = member.as_str()?;
    match member.name() {
        "integer" => whole(written).map(Value::Integer),
        "text" => Some(Value::Text(written.to_owned())),
        "bytes" => decode_base64(written).map(Value::Bytes),
        _ => None,
    }
}

/// The one member of `object`, where it has one alone.
fn one(object: Object<'_>) -> Option<Node<'_>> {
    let mut members = object.members();
    let first = members.next()?;
    members.next().is_none().then_some(first)
}

/// The whole number `written` writes, where it writes it as the number
/// writes itself: with no `+`, no leading zero and no `-0`.
fn whole<N: std::str::FromStr + ToString>(written: &str) -> Option<N> {
    let number: N = written.parse().ok()?;
    (number.to_string() == written).then_some(number)
}

#[cfg(test)]
mod tests;
