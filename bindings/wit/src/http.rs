//! Byte ranges, written, read and held to what was asked.

use lunarlight_bridge::{Failure as Failed, http};
use serde_json::{Value, json};

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::http::{
    Answer as Answered, ByteRange, ContentRange, Failure, Guest, Ranges, Received, Refusal, Span,
};
use crate::crossing::{Answer, answered, kind, quiet};

impl From<Failed> for Failure {
    fn from(failure: Failed) -> Self {
        let at = failure.detail.get("at").cloned();
        Self {
            kind: kind(&failure, at, Refusal::Other),
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

/// `range` as the bridge reads one, each position its digits.
fn written(range: &ByteRange) -> Value {
    match range {
        ByteRange::Span(Span { first, last }) => {
            json!({ "first": first.to_string(), "last": last.to_string() })
        }
        ByteRange::Onward(first) => json!({ "first": first.to_string() }),
        ByteRange::Suffix(length) => json!({ "suffix": length.to_string() }),
    }
}

/// A range the bridge read, its first and its last byte or how many of the
/// last it asks for.
fn read(range: &Value) -> Option<ByteRange> {
    let position = |name: &str| range.get(name)?.as_str()?.parse().ok();
    match (position("first"), position("last"), position("suffix")) {
        (Some(first), Some(last), _) => Some(ByteRange::Span(Span { first, last })),
        (Some(first), None, _) => Some(ByteRange::Onward(first)),
        (None, _, suffix) => suffix.map(ByteRange::Suffix),
    }
}

impl Guest for Component {
    fn write_range(ranges: Vec<ByteRange>) -> Result<String, Failure> {
        quiet();
        let ranges: Vec<Value> = ranges.iter().map(written).collect();
        Ok(http::write_range(&Value::Array(ranges).to_string())?)
    }

    fn read_range(field: String) -> Result<Ranges, Failure> {
        quiet();
        let mut answer = Answer::of(&http::read_range(&field)?)?;
        let ranges: Vec<Value> = answer.field("ranges")?;
        Ok(Ranges {
            ranges: ranges.iter().filter_map(read).collect(),
            written: answer.field("written")?,
        })
    }

    fn read_content_range(field: String) -> Result<ContentRange, Failure> {
        quiet();
        Ok(answered(&http::read_content_range(&field)?)?)
    }

    fn answer_range(
        method: String,
        headers: Vec<(String, String)>,
        length: u64,
    ) -> Result<Answered, Failure> {
        quiet();
        let length = length.to_string();
        let request = json!({ "method": method, "headers": headers, "length": length });
        Ok(answered(&http::answer_range(&request.to_string())?)?)
    }

    fn received_range(
        asked: Option<String>,
        status: u16,
        headers: Vec<(String, String)>,
    ) -> Result<Received, Failure> {
        quiet();
        let came = json!({ "asked": asked, "status": status, "headers": headers });
        let received = http::received_range(&came.to_string())?;
        // A part is an object, and the whole its name.
        Ok(match answered(&received)? {
            Value::String(_) => Received::Whole,
            _ => Received::Part(answered(&received)?),
        })
    }
}
