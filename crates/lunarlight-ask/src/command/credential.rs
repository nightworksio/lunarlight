//! The credential a question is asked with, from the environment or the
//! standard input, and kept out of everything that is written.

use std::io::Read;

use lunarlight_problem::Problem;
use lunarlight_secret::{Secret, SecretError, Secrets, redaction, without_secrets};
use serde_json::Value;

use super::call::{Call, JOB_TOKEN, TOKEN_ENV, TOKEN_STDIN, USER};
use super::explain::{failed, usage};

use crate::messages;

/// The most bytes of a credential read from the standard input.
pub(super) const MOST_CREDENTIAL_BYTES: usize = 64 << 10;

/// The fewest bytes of a credential. A shorter one stands in an answer by
/// chance, in a digest or a version, and taken out of it there would leave
/// another answer, which a script takes for the service's.
const LEAST_CREDENTIAL_BYTES: usize = 8;

/// The fewest bytes of the start of a credential that are taken for one, at
/// the end of what was said, which is cut to a length.
const LEAST_START_BYTES: usize = 4;

/// The member of an answer whose names are a service's own, and no words of
/// this command.
const ANNOTATIONS: &str = "annotations";

/// The credential `call` names, where it names one.
///
/// # Errors
///
/// Where it names two, one that is not there or too short to be kept out of
/// an answer, or an account and no credential of it.
pub(super) async fn read(
    call: &Call,
    secrets: &impl Secrets,
    input: &mut impl Read,
) -> Result<Option<Secret<String>>, Problem> {
    let secret = match (call.one(TOKEN_ENV), call.has(TOKEN_STDIN)) {
        (Some(_), true) => {
            return Err(usage(&messages::explained_credential_one_place()));
        }
        (Some(name), false) => Some(variable(name, secrets).await?),
        (None, true) => Some(handed(input)?),
        (None, false) => None,
    };
    let short = |secret: &Secret<String>| secret.expose().len() < LEAST_CREDENTIAL_BYTES;
    if secret.as_ref().is_some_and(short) {
        return Err(usage(&messages::explained_credential_short(
            LEAST_CREDENTIAL_BYTES,
        )));
    }
    if secret.is_none() && (call.has(USER) || call.has(JOB_TOKEN)) {
        return Err(usage(&messages::explained_credential_unneeded()));
    }
    Ok(secret)
}

/// The secret the variable `name` holds, or the file `name` with `_FILE`
/// after it names.
///
/// The name is never quoted where it is refused: a caller who hands over
/// the credential in its place would find it in a log.
async fn variable(name: &str, secrets: &impl Secrets) -> Result<Secret<String>, Problem> {
    let written = name.starts_with(|first: char| first.is_ascii_uppercase() || first == '_')
        && name
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_');
    if !written {
        return Err(usage(&messages::explained_credential_variable()));
    }
    secrets.get(name).await.map_err(|error| {
        usage(&match error {
            SecretError::Missing { .. } => messages::explained_credential_unset(),
            SecretError::Clashing { .. } => messages::explained_credential_clashing(),
            _ => messages::explained_credential_unreadable(),
        })
    })
}

/// The secret on the standard input, less one line ending.
fn handed(input: &mut impl Read) -> Result<Secret<String>, Problem> {
    let text = Secret::<String>::new(text(input, MOST_CREDENTIAL_BYTES)?);
    let held = text.expose();
    let line = held.strip_suffix('\n').unwrap_or(held);
    let line = line.strip_suffix('\r').unwrap_or(line);
    if line.is_empty() {
        return Err(usage(&messages::explained_credential_empty()));
    }
    Ok(Secret::new(line))
}

/// The standard input, read to its end as a text of at most `most` bytes.
///
/// # Errors
///
/// Where it is longer, which is told by the one byte more that is read, is
/// no text, or cannot be read.
pub(super) fn text(input: &mut impl Read, most: usize) -> Result<String, Problem> {
    let past = most.saturating_add(1);
    // As long as it may get, so that no part of a credential is left behind
    // where the text outgrew its room.
    let mut read = Vec::with_capacity(past);
    input
        .take(u64::try_from(past).unwrap_or(u64::MAX))
        .read_to_end(&mut read)
        .map_err(|why| failed(&messages::explained_failed_input(), &why))?;
    if read.len() > most {
        return Err(usage(&messages::explained_input_long(most)));
    }
    String::from_utf8(read).map_err(|_| usage(&messages::explained_input_text()))
}

/// `text` with `secret` taken out, wherever it stands.
pub(super) fn withheld(text: &str, secret: Option<&Secret<String>>) -> String {
    without_secrets(text, secret, |secret| redaction(secret.name()))
}

/// `problem` with `secret` taken out of what was said of it.
///
/// An engine keeps so many characters of what a service said, so the
/// credential may be cut there: a start of it at the end goes too.
pub(super) fn kept_out(problem: Problem, secret: Option<&Secret<String>>) -> Problem {
    let Some(said) = problem.detail().map(|said| withheld(said, secret)) else {
        return problem;
    };
    let cut = secret.and_then(|secret| {
        let whole = secret.expose();
        let rest = (LEAST_START_BYTES..whole.len())
            .rev()
            .filter_map(|bytes| whole.get(..bytes))
            .find_map(|start| said.strip_suffix(start))?;
        Some(format!("{rest}{}", redaction(secret.name())))
    });
    problem.with_detail(&cut.unwrap_or(said))
}

/// `value` with `secret` taken out of every text in it, and of every name a
/// service gave. The names this command gives are what a script reads the
/// answer by, and stay what they are.
///
/// It goes as deep as an answer nests, which each question's own code
/// writes, so nothing a service says makes it deeper.
pub(super) fn without(value: Value, secret: Option<&Secret<String>>) -> Value {
    match value {
        Value::String(text) => Value::String(withheld(&text, secret)),
        Value::Array(items) => items
            .into_iter()
            .map(|item| without(item, secret))
            .collect(),
        Value::Object(members) => members
            .into_iter()
            .map(|(name, member)| {
                let member = match member {
                    Value::Object(theirs) if name == ANNOTATIONS => theirs
                        .into_iter()
                        .map(|(name, text)| (withheld(&name, secret), without(text, secret)))
                        .collect(),
                    member => without(member, secret),
                };
                (name, member)
            })
            .collect(),
        plain => plain,
    }
}
