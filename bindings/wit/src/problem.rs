//! A problem's document, and the waits of a retry.

use lunarlight_bridge::{Failure as Failed, problem};
use serde::de::IgnoredAny;
use serde_json::{Deserializer, Value, json};

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::problem::{
    Again, Backoff, Declared, Failure, Guest, Problem, Refusal, SaidOnce, Written,
};
use crate::crossing::{Answer, MOST_DEPTH, Request, answered, quiet, unread};

refused!(Failure, Refusal);

/// `chain` as the bridge reads a problem: its first, each of the rest the
/// cause of the one before it, and its code with the index it is in.
fn written(chain: &[Problem]) -> Result<Value, Failed> {
    if chain.len() > MOST_DEPTH {
        return Err(Failed::new(
            Failed::REQUEST,
            "a chain is of more problems than are read",
        ));
    }
    let problem = chain.iter().rev().try_fold(Value::Null, |cause, problem| {
        let mut one = Request::of(problem)?.json;
        let index = one.get_mut("index").map(Value::take);
        if let Some(declared) = one.get_mut("declared").and_then(Value::as_object_mut) {
            declared.insert("index".to_owned(), index.unwrap_or_default());
        }
        if let Some(fields) = one.as_object_mut() {
            fields.remove("index");
            if !cause.is_null() {
                fields.insert("cause".to_owned(), cause);
            }
        }
        Ok::<_, Failed>(one)
    })?;
    if problem.is_null() {
        return Err(Failed::new(
            Failed::REQUEST,
            "a chain of no problem is none",
        ));
    }
    Ok(problem)
}

/// The document `answer` holds, `{"document":…,"exit":…}`, as the text the
/// crate wrote: read as a value and written again, its members would stand
/// in another order.
///
/// # Errors
///
/// As [`answered`].
fn document(answer: &str) -> Result<&str, Failed> {
    let rest = answer.strip_prefix("{\"document\":").ok_or_else(unread)?;
    // The first value of what is left, and where it ends.
    let mut values = Deserializer::from_str(rest).into_iter::<IgnoredAny>();
    match values.next() {
        Some(Ok(IgnoredAny)) => rest.get(..values.byte_offset()).ok_or_else(unread),
        _ => Err(unread()),
    }
}

impl Guest for Component {
    fn document(chain: Vec<Problem>) -> Result<Written, Failure> {
        // An empty chain reaches the engine with no request read.
        quiet();
        let answer = problem::document(&written(&chain)?.to_string())?;
        Ok(Written {
            document: document(&answer)?.to_owned(),
            exit: Answer::of(&answer)?.field("exit")?,
        })
    }

    fn folded(problems: Vec<Vec<Problem>>) -> Result<Vec<SaidOnce>, Failure> {
        // No list of problems, or only empty chains, reach the engine with no
        // request read.
        quiet();
        let problems = problems
            .iter()
            .map(|chain| written(chain))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(answered(&problem::folded(
            &Value::Array(problems).to_string(),
        )?)?)
    }

    fn explained(declared: Declared) -> Result<bool, Failure> {
        Ok(problem::explained(&Request::of(&declared)?.text())?)
    }

    fn retry(
        attempts: u32,
        backoff: Option<Backoff>,
        attempt: u32,
        draw: Option<u64>,
    ) -> Result<Again, Failure> {
        let retry = json!({
            "retry": { "attempts": attempts, "backoff": backoff },
            "attempt": attempt,
            "draw": draw,
        });
        Ok(answered(&problem::retry(&Request::of(&retry)?.text())?)?)
    }
}
