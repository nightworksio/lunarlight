//! A query a caller writes, asked of a forge's GraphQL API, and what it
//! answers: its data, kept beside the errors it lists, and the rate limit.
//!
//! A GraphQL API answers what it could of a query and lists what it could
//! not beside it, a field the token may not see among them, so an answer
//! with data and errors is an answer: the caller reads what came, and the
//! errors say what did not. An answer with no data is refused by what its
//! errors say, and the rate limit refuses a query whatever came with it.
//!
//! GitHub counts a query by the nodes it may answer, not as one request:
//! a query asks for at most [`GRAPHQL_MOST_FIRST`] items of a connection
//! and [`GRAPHQL_MOST_NODES`] nodes in all, and one that asks
//! [`GRAPHQL_RATE_LIMIT_FIELD`] beside its fields is told what it cost and what
//! is left.

use std::collections::BTreeMap;

use jiff::Timestamp;
use lunarlight_http::{Flow, Request, Response, Step};
use lunarlight_secret::withheld::Quoted;
use serde::Deserialize;
use serde_json::Value;

use crate::answer::{Counted, at, checked, declined, json, kept, limited_in_body};
use crate::api::{Api, Forge};
use crate::error::{Error, Kind};
use crate::graphql::{
    Connection, GRAPHQL_RATE_LIMITED, Paged, found, kind, limited, not_there, request,
};
use crate::list::List;
use crate::repository::MOST_NUMBER;

/// The field a GitHub query asks beside its own to be told its rate
/// limit, which [`Answered::rate_limit`] reads.
pub const GRAPHQL_RATE_LIMIT_FIELD: &str = "rateLimit { limit remaining used resetAt cost }";

/// The most items GitHub answers of one connection in one query: it
/// refuses a `first` or `last` past it.
pub const GRAPHQL_MOST_FIRST: u64 = 100;

/// The most nodes one GitHub query may answer, counted as each connection's
/// `first` times the nodes of the one it is in: GitHub refuses a query that
/// may answer more before it runs it.
pub const GRAPHQL_MOST_NODES: u64 = 500_000;

/// The `first` a GitHub query asks of a connection for `wanted` items: at
/// least one, as GitHub refuses none, and at most
/// [`GRAPHQL_MOST_FIRST`].
#[must_use]
pub fn graphql_first(wanted: usize) -> u64 {
    u64::try_from(wanted).map_or(GRAPHQL_MOST_FIRST, |wanted| {
        wanted.clamp(1, GRAPHQL_MOST_FIRST)
    })
}

impl Api {
    /// The flow that asks its GraphQL API `query` with `variables`, a query
    /// that changes nothing, so its request may be sent again where it
    /// failed in a way that may pass.
    #[must_use]
    pub fn graphql(&self, query: &str, variables: &Value) -> Querying {
        Querying::new(self.forge(), request(self, query, variables).repeatable())
    }

    /// The flow that asks its GraphQL API the mutation `query` with
    /// `variables`: one that changes what it names, so its request is not
    /// sent again on its own.
    #[must_use]
    pub fn graphql_mutation(&self, query: &str, variables: &Value) -> Querying {
        Querying::new(self.forge(), request(self, query, variables))
    }

    /// The listing of a connection a caller's `query` asks for, at the path
    /// `at` of the fields of its data, such as `["repository", "issues"]`,
    /// read page by page as the crate reads its own: each page asked with
    /// `variables`, `$first` the items a page holds, as
    /// [`graphql_first`] holds it, and `$after` the cursor the page before
    /// ended at, `null` on the first. The query declares both and asks the
    /// connection for its `nodes` and its `pageInfo { hasNextPage
    /// endCursor }`, and may ask its `totalCount`.
    ///
    /// The listing finds nothing where the first answer names no such
    /// connection, as where a field on the path is `null`, or GitHub says
    /// the thing it asks of is not there; and is [`Kind::Missing`] where a
    /// later answer does, so the pages read before it are not taken for
    /// all of it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadName`] where `at` is empty or names an empty field, or
    /// `variables` is no object, which `$first` and `$after` are set in.
    pub fn connection(
        &self,
        query: &str,
        variables: &Value,
        at: &[&str],
    ) -> Result<List<Value>, Error> {
        let mut variables = variables.clone();
        let Some(asked) = variables.as_object_mut() else {
            return Err(Error::new(Kind::BadName));
        };
        if at.is_empty() || at.iter().any(|field| field.is_empty()) {
            return Err(Error::new(Kind::BadName));
        }
        let first = graphql_first(self.read_within().page_on(self.forge()));
        asked.insert("first".to_owned(), Value::from(first));
        asked.insert("after".to_owned(), Value::Null);
        let at = at.iter().map(|field| (*field).to_owned()).collect();
        Ok(List::connection(
            self,
            query,
            variables,
            at,
            std::convert::identity,
        ))
    }
}

/// The page of the connection at the path `at` of the data `forge`
/// answered in `response`, or none where the answer names no such
/// connection: a field on the path is not there or `null`, or GitHub says
/// what the query asks of is not there.
///
/// # Errors
///
/// As any answer is refused, and as a listing's GraphQL answer is, where it
/// lists other errors; [`Kind::Malformed`] where it is no GraphQL answer,
/// an object of a key more than once among them, or what is at `at` is no
/// connection.
pub(crate) fn connection(
    forge: Forge,
    response: &Response,
    at: &[String],
) -> Result<Option<Paged<Value>>, Error> {
    once(checked(forge, response)?)?;
    let Some(data) = found::<Value>(forge, response)? else {
        return Ok(None);
    };
    let mut node = &data;
    for field in at {
        match node.get(field) {
            None | Some(Value::Null) => return Ok(None),
            Some(below) => node = below,
        }
    }
    if !node.is_object() {
        return Err(Error::new(Kind::Malformed));
    }
    let connection =
        Connection::<Value>::deserialize(node).map_err(|_| Error::new(Kind::Malformed))?;
    connection.paged().map(Some)
}

/// The flow of a query a caller wrote, as [`Api::graphql`] and
/// [`Api::graphql_mutation`] make it: what the forge answered of it.
#[derive(Debug)]
pub struct Querying {
    forge: Forge,
    request: Request,
}

impl Querying {
    const fn new(forge: Forge, request: Request) -> Self {
        Self { forge, request }
    }
}

impl Flow for Querying {
    type Output = Answered;
    type Error = Error;

    fn start(&mut self) -> Request {
        self.request.clone()
    }

    /// # Errors
    ///
    /// As any answer is refused, and [`Kind::Malformed`] where the body is
    /// no GraphQL answer, an object of a key more than once among them;
    /// [`Kind::RateLimited`] where an error it lists is of the type
    /// [`GRAPHQL_RATE_LIMITED`], whatever data came with it, or where it
    /// answers no data and its errors are the rate limit's, with how long
    /// until it resets where the forge said; and [`Kind::Declined`] where
    /// it answers no data and lists other errors. Each says the message of
    /// every error, as its text, or as its JSON where it is not one, joined
    /// by `; `.
    fn answer(&mut self, response: Response) -> Result<Step<Answered>, Error> {
        answered(self.forge, &response).map(Step::Done)
    }
}

/// What a forge answered a query: its data, where it answered any, and
/// the errors it listed of what it could not answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Answered {
    data: Option<Value>,
    errors: Vec<Unresolved>,
    rate_limit: Option<RateLimit>,
}

impl Answered {
    /// The data, as the query asked for it. It is all of it where no error
    /// is listed, and else what the forge could answer: a field it could
    /// not is `null`, and an error says why.
    #[must_use]
    pub const fn data(&self) -> Option<&Value> {
        self.data.as_ref()
    }

    /// The data, taken.
    #[must_use]
    pub fn into_data(self) -> Option<Value> {
        self.data
    }

    /// The errors the forge listed beside the data, each of a part of the
    /// query it could not answer, in the order it listed them.
    #[must_use]
    pub fn errors(&self) -> &[Unresolved] {
        &self.errors
    }

    /// The rate limit the query was counted against, where it asked
    /// [`GRAPHQL_RATE_LIMIT_FIELD`] at its root, as GitHub answers it.
    #[must_use]
    pub const fn rate_limit(&self) -> Option<RateLimit> {
        self.rate_limit
    }
}

/// GitHub's GraphQL rate limit, as a query that asks [`GRAPHQL_RATE_LIMIT_FIELD`]
/// is told it: the points an hour allows, those left, those used, when
/// they are given back, and what the query cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RateLimit {
    limit: u64,
    remaining: u64,
    used: Option<u64>,
    reset: Timestamp,
    cost: Option<u64>,
}

impl RateLimit {
    /// The points the hour allows.
    #[must_use]
    pub const fn limit(&self) -> u64 {
        self.limit
    }

    /// The points left until [`reset`](Self::reset).
    #[must_use]
    pub const fn remaining(&self) -> u64 {
        self.remaining
    }

    /// The points used this hour, where the query asked.
    #[must_use]
    pub const fn used(&self) -> Option<u64> {
        self.used
    }

    /// When every point is given back.
    #[must_use]
    pub const fn reset(&self) -> Timestamp {
        self.reset
    }

    /// The points the query cost, where it asked.
    #[must_use]
    pub const fn cost(&self) -> Option<u64> {
        self.cost
    }
}

/// GitHub's `rateLimit` node, as it is read.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Told {
    limit: Counted,
    remaining: Counted,
    #[serde(default)]
    used: Option<Counted>,
    reset_at: String,
    #[serde(default)]
    cost: Option<Counted>,
}

/// The rate limit `data` names at its root, where it names one.
///
/// # Errors
///
/// [`Kind::Malformed`] where it names one that is not GitHub's
/// `rateLimit`: a query that asks for it is told it.
fn rate_limit(data: &Value) -> Result<Option<RateLimit>, Error> {
    let Some(node) = data.get("rateLimit").filter(|node| !node.is_null()) else {
        return Ok(None);
    };
    if !node.is_object() {
        return Err(Error::new(Kind::Malformed));
    }
    let read: Told = Told::deserialize(node).map_err(|_| Error::new(Kind::Malformed))?;
    Ok(Some(RateLimit {
        limit: read.limit.0,
        remaining: read.remaining.0,
        used: read.used.map(|used| used.0),
        reset: at(&read.reset_at)?,
        cost: read.cost.map(|cost| cost.0),
    }))
}

/// A part of a query the forge could not resolve, as a GraphQL answer lists
/// it among its `errors`: what it says, the kind it names itself by, and the
/// path to the field it is of. It is no error of the call, which answered:
/// the rest of the data stands beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unresolved {
    message: Option<Quoted>,
    kind: Option<String>,
    path: Vec<PathPart>,
}

impl Unresolved {
    /// What it says, as its text, or as its JSON where it is not one, at
    /// most [`MOST_SAID`](crate::MOST_SAID) characters of it, with anything that reads as a
    /// credential withheld; none where it says nothing.
    #[must_use]
    pub const fn message(&self) -> Option<&Quoted> {
        self.message.as_ref()
    }

    /// The kind it names itself by: its `type`, as GitHub writes one, such
    /// as `NOT_FOUND` or `FORBIDDEN`, or else the `code` of its
    /// `extensions`, as GraphQL's convention has a server write one.
    #[must_use]
    pub fn kind(&self) -> Option<&str> {
        self.kind.as_deref()
    }

    /// The path to the field it is of, from the query's own: empty where it
    /// is of the query as a whole.
    #[must_use]
    pub fn path(&self) -> &[PathPart] {
        &self.path
    }

    /// Which of the things a query asks of it is of, where its path begins
    /// at an alias as [`aliased`] reads one: `1` for `m1`.
    fn alias(&self) -> Option<usize> {
        let Some(PathPart::Field(name)) = self.path.first() else {
            return None;
        };
        let index = name.strip_prefix('m')?.parse().ok()?;
        (format!("m{index}") == *name).then_some(index)
    }
}

/// A step of the path to a field: a field by its name, or the alias it was
/// asked by, or an item of a list by its index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PathPart {
    /// A field, by its name or alias.
    Field(String),
    /// An item of a list, by its index from `0`: at most
    /// [`MOST_NUMBER`](crate::MOST_NUMBER), as no list is longer, and
    /// JavaScript holds no larger whole number exactly.
    Index(u64),
}

/// A GraphQL answer, as it is read: its data as whatever JSON it is, and
/// each error as it is written.
#[derive(Deserialize)]
struct Envelope {
    #[serde(default)]
    data: Option<Value>,
    #[serde(default)]
    errors: Vec<Value>,
}

/// What `forge` answered a query in `response`, as [`Querying`] reads it.
pub(crate) fn answered(forge: Forge, response: &Response) -> Result<Answered, Error> {
    let body = checked(forge, response)?;
    once(body)?;
    let envelope: Envelope = json(body)?;
    let errors = envelope
        .errors
        .iter()
        .map(unresolved)
        .collect::<Result<Vec<_>, _>>()?;
    let typed = errors
        .iter()
        .any(|error| error.kind.as_deref() == Some(GRAPHQL_RATE_LIMITED));
    if typed {
        return Err(limited_in_body(response, &said(&errors)));
    }
    match envelope.data {
        Some(data) => Ok(Answered {
            rate_limit: rate_limit(&data)?,
            data: Some(data),
            errors,
        }),
        None if errors.is_empty() => Err(Error::new(Kind::Malformed)),
        None if limited(forge, response, &envelope.errors) => {
            Err(limited_in_body(response, &said(&errors)))
        }
        None => Err(declined(response.status, &said(&errors))),
    }
}

/// What `errors` say, each message joined to the next by `; `.
pub(crate) fn said(errors: &[Unresolved]) -> String {
    let said: Vec<&str> = errors
        .iter()
        .filter_map(|error| error.message.as_ref().map(Quoted::as_str))
        .collect();
    said.join("; ")
}

/// What `forge` answered in `response` a query of `count` things, the first
/// under the alias `m0`, the next under `m1`: each as the JSON at its alias,
/// `null` where it is not there, or the first error the forge lists of it
/// or of a field below it, whatever it answered at the alias beside that, as
/// it is a part of the thing and no more. One the token may not see leaves
/// the others read.
///
/// # Errors
///
/// As [`checked`] says; [`Kind::Malformed`] where the body is not a GraphQL
/// answer, or leaves an alias out; [`Kind::RateLimited`] where its errors
/// are the rate limit's, as [`limited`] tells, which refuses the query
/// whole; and [`Kind::Declined`] where an error is of none of the aliases,
/// or no data came, which is no answer of any of them.
pub(crate) fn aliased(
    forge: Forge,
    response: &Response,
    count: usize,
) -> Result<Vec<Result<Value, Unresolved>>, Error> {
    let envelope: Envelope = json(checked(forge, response)?)?;
    let errors = envelope
        .errors
        .iter()
        .map(unresolved)
        .collect::<Result<Vec<_>, _>>()?;
    let mut refused = BTreeMap::new();
    if !envelope.errors.iter().all(not_there) {
        if limited(forge, response, &envelope.errors) {
            return Err(limited_in_body(response, &said(&errors)));
        }
        let member = |error: &Unresolved| error.alias().filter(|index| *index < count);
        if envelope.data.is_none() || errors.iter().any(|error| member(error).is_none()) {
            return Err(declined(response.status, &said(&errors)));
        }
        for (raw, error) in envelope.errors.iter().zip(errors) {
            if let Some(index) = member(&error).filter(|_| !not_there(raw)) {
                refused.entry(index).or_insert(error);
            }
        }
    }
    let Some(Value::Object(mut data)) = envelope.data else {
        return Err(Error::new(Kind::Malformed));
    };
    (0..count)
        .map(|index| match refused.remove(&index) {
            Some(error) => Ok(Err(error)),
            None => data
                .remove(&format!("m{index}"))
                .map(Ok)
                .ok_or_else(|| Error::new(Kind::Malformed)),
        })
        .collect()
}

/// The arrays and objects open at once that the reader of an answer takes,
/// as serde's reader does: it refuses the 128th.
const DEPTH: usize = 127;

/// That `body` is JSON with no object of a key more than once: data a
/// caller reads as whatever JSON it is would be read as one value of the
/// key by some readers and as the other by others.
pub(crate) fn once(body: &[u8]) -> Result<(), Error> {
    let malformed = |_| Error::new(Kind::Malformed);
    let text = std::str::from_utf8(body).map_err(|_| Error::new(Kind::Malformed))?;
    let limits = lunarlight_json::Limits::new()
        .bytes(usize::MAX)
        .depth(DEPTH);
    let options = lunarlight_json::Options::new().limits(limits);
    lunarlight_json::parse_unique(text, &options).map_err(malformed)?;
    Ok(())
}

/// `error`, an object as a GraphQL answer lists one, read: its message, its
/// kind, and its path, each step a name or an index.
///
/// # Errors
///
/// [`Kind::Malformed`] where it is no object, or its path is no list of
/// names and indexes.
fn unresolved(error: &Value) -> Result<Unresolved, Error> {
    if !error.is_object() {
        return Err(Error::new(Kind::Malformed));
    }
    let message = error.get("message").and_then(|message| match message {
        Value::Null => None,
        Value::String(text) => kept(text),
        other => kept(&other.to_string()),
    });
    let path = match error.get("path") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(steps)) => steps
            .iter()
            .map(|step| match step {
                Value::String(name) => Ok(PathPart::Field(name.clone())),
                Value::Number(index) => index
                    .as_u64()
                    .filter(|index| *index <= MOST_NUMBER)
                    .map(PathPart::Index)
                    .ok_or_else(|| Error::new(Kind::Malformed)),
                _ => Err(Error::new(Kind::Malformed)),
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(Error::new(Kind::Malformed)),
    };
    Ok(Unresolved {
        message,
        kind: kind(error).map(ToOwned::to_owned),
        path,
    })
}

#[cfg(test)]
mod tests;
