//! `http`'s byte ranges, over the component.

use serde_json::{Value, json};

use super::{Failure, failed, written};
use crate::caller::nightworksio::lunarlight::http as wit;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        failed(
            &failure.kind,
            failure.message,
            |_| json!({ "at": failure.at }),
        )
    }
}

/// The range a runner writes as `given`, its positions the digits of each.
fn asked(given: &Value) -> wit::ByteRange {
    let position = |name: &str| given[name].as_str().map(|digits| digits.parse().unwrap());
    match (position("first"), position("last"), position("suffix")) {
        (Some(first), Some(last), None) => wit::ByteRange::Span(wit::Span { first, last }),
        (Some(first), None, None) => wit::ByteRange::Onward(first),
        (None, None, Some(length)) => wit::ByteRange::Suffix(length),
        _ => panic!("{given} is no range"),
    }
}

/// `range` as the bridge writes one.
fn shown(range: &wit::ByteRange) -> Value {
    let (first, last, suffix) = match range {
        wit::ByteRange::Span(span) => (Some(span.first), Some(span.last), None),
        wit::ByteRange::Onward(first) => (Some(*first), None, None),
        wit::ByteRange::Suffix(length) => (None, None, Some(*length)),
    };
    let digits = |position: Option<u64>| position.map(|position| position.to_string());
    json!({ "first": digits(first), "last": digits(last), "suffix": digits(suffix) })
}

pub fn write_range(ranges: &str) -> Result<String, Failure> {
    let ranges: Vec<Value> = serde_json::from_str(ranges).unwrap();
    let ranges: Vec<_> = ranges.iter().map(asked).collect();
    Ok(wit::write_range(&ranges)?)
}

pub fn read_range(field: &str) -> Result<String, Failure> {
    let read = wit::read_range(field)?;
    let ranges: Vec<Value> = read.ranges.iter().map(shown).collect();
    Ok(json!({ "ranges": ranges, "written": read.written }).to_string())
}

pub fn read_content_range(field: &str) -> Result<String, Failure> {
    Ok(written(&wit::read_content_range(field)?))
}

/// The headers `given` holds.
fn headers(given: &Value) -> Vec<(String, String)> {
    serde_json::from_value(given["headers"].clone()).unwrap()
}

pub fn answer_range(request: &str) -> Result<String, Failure> {
    let given: Value = serde_json::from_str(request).unwrap();
    let length = given["length"].as_str().unwrap().parse().unwrap();
    let method = given["method"].as_str().unwrap();
    Ok(written(&wit::answer_range(
        method,
        &headers(&given),
        length,
    )?))
}

pub fn received_range(came: &str) -> Result<String, Failure> {
    let given: Value = serde_json::from_str(came).unwrap();
    let status = u16::try_from(given["status"].as_u64().unwrap()).unwrap();
    let received = wit::received_range(given["asked"].as_str(), status, &headers(&given))?;
    Ok(match received {
        wit::Received::Whole => json!("whole").to_string(),
        wit::Received::Part(range) => written(&range),
    })
}
