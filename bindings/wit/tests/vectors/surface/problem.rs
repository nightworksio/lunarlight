//! `problem`, over the component.

use lunarlight_bridge::problem as bridge;
use serde_json::{Value, json};

use super::{Failure, typed, unsaid, written};
use crate::caller::nightworksio::lunarlight::problem as wit;

refused!(wit::Failure);

/// What a runner writes as `problem`, as the chain the world has: each
/// problem and then its cause, with what may be left out of its JSON.
fn chain(problem: &Value) -> Option<Vec<wit::Problem>> {
    let mut chain = Vec::new();
    let mut next = Some(problem.clone());
    while let Some(mut one) = next.filter(|one| !one.is_null()) {
        next = Some(one["cause"].take());
        one["index"] = one["declared"]["index"].take();
        if one["declared"]["severity"].is_null() {
            one["declared"]["severity"] = json!("error");
        }
        if one["state"].is_null() {
            one["state"] = json!("actionable");
        }
        if one["members"].is_null() {
            one["members"] = json!([]);
        }
        chain.push(typed(&one.to_string(), &[])?);
    }
    Some(chain)
}

pub fn document(problem: &str) -> Result<String, Failure> {
    let given: Value = serde_json::from_str(problem).unwrap();
    let Some(chain) = chain(&given) else {
        unsaid("problem.declared");
        return bridge::document(problem);
    };
    let written = wit::document(&chain)?;
    Ok(format!(
        "{{\"document\":{},\"exit\":{}}}",
        written.document, written.exit
    ))
}

pub fn folded(problems: &str) -> Result<String, Failure> {
    let given: Vec<Value> = serde_json::from_str(problems).unwrap();
    let Some(chains) = given.iter().map(chain).collect::<Option<Vec<_>>>() else {
        unsaid("problem.declared");
        return bridge::folded(problems);
    };
    Ok(written(&wit::folded(&chains)?))
}

pub fn explained(declared: &str) -> Result<bool, Failure> {
    let mut given: Value = serde_json::from_str(declared).unwrap();
    let named = given.get("index").is_some();
    if given["severity"].is_null() {
        given["severity"] = json!("error");
    }
    match typed::<wit::Declared>(&given.to_string(), &[]) {
        Some(declared) if !named => Ok(wit::explained(&declared)?),
        _ => {
            unsaid("problem.declared");
            bridge::explained(declared)
        }
    }
}

pub fn retry(retry: &str) -> Result<String, Failure> {
    let given: Value = serde_json::from_str(retry).unwrap();
    let count = |value: &Value| value.as_u64().and_then(|count| u32::try_from(count).ok());
    let attempts = count(&given["retry"]["attempts"]);
    let backoff: Option<Option<wit::Backoff>> =
        serde_json::from_value(given["retry"]["backoff"].clone()).ok();
    let draw: Option<Option<u64>> = serde_json::from_value(given["draw"].clone()).ok();
    let (Some(attempts), Some(backoff), Some(attempt), Some(draw)) =
        (attempts, backoff, count(&given["attempt"]), draw)
    else {
        unsaid("problem.retry");
        return bridge::retry(retry);
    };
    Ok(written(&wit::retry(attempts, backoff, attempt, draw)?))
}
