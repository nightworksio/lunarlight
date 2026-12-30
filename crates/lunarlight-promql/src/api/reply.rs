//! The answers of the API, in JSON as Prometheus writes it.

use std::collections::BTreeSet;
use std::fmt::Display;
use std::ops::Range;

use lunarlight_exposition::number;
use lunarlight_json::quote_into;

use super::TRUNCATED;
use crate::answer::{Answer, Cost, Value};
use crate::error::{Error, Kind};
use crate::labels::Labels;
use crate::samples::{Metadata, Sample};

/// The powers of ten a value is written without an exponent for.
const PLAIN: Range<i32> = -6..21;

/// The answer to a request.
///
/// Open to fields to come, as [`Answer`] is: a caller reads one and never
/// builds or matches it whole.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reply {
    /// The status, as HTTP numbers them.
    pub status: u16,
    /// The body, which is JSON.
    pub body: String,
    /// What it cost, where it was worked out from series, for whoever serves
    /// it to note: the body does not say, as Prometheus' does not.
    pub cost: Option<Cost>,
}

/// Why a request was not answered, as the API sorts it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Failure {
    /// A parameter is missing or is none.
    BadData,
    /// The query could not be worked out.
    Execution,
    /// It took too long.
    Timeout,
    /// The samples could not be read.
    Internal,
}

impl Failure {
    /// Its name in an answer, and the status of that answer.
    const fn told(self) -> (&'static str, u16) {
        match self {
            Self::BadData => ("bad_data", 400),
            Self::Execution => ("execution", 422),
            Self::Timeout => ("timeout", 503),
            Self::Internal => ("internal", 500),
        }
    }
}

/// Why a request was not answered, and in which words.
#[derive(Debug)]
pub(super) struct Failed {
    failure: Failure,
    why: String,
}

impl Failed {
    /// That a request failed in the way `failure`, because of `why`.
    pub(super) const fn new(failure: Failure, why: String) -> Self {
        Self { failure, why }
    }

    /// That the parameter `name` is none, because of `why`.
    pub(super) fn parameter(name: &str, why: &dyn Display) -> Self {
        Self::new(
            Failure::BadData,
            format!("invalid parameter \"{name}\": {why}"),
        )
    }

    /// That the store did not answer which series there are. Prometheus
    /// says so as it says that a query cannot be worked out.
    pub(super) fn store(kind: Kind) -> Self {
        Self::new(Failure::Execution, kind.to_string())
    }

    /// The answer that says so.
    pub(super) fn reply(self) -> Reply {
        let (name, status) = self.failure.told();
        let mut body = format!("{{\"status\":\"error\",\"errorType\":\"{name}\",\"error\":");
        quote_into(&mut body, &self.why);
        body.push('}');
        Reply {
            status,
            body,
            cost: None,
        }
    }
}

/// A query that was read and could not be answered.
impl From<Error> for Failed {
    fn from(error: Error) -> Self {
        let failure = match error.reason() {
            Kind::TimedOut => Failure::Timeout,
            Kind::Samples(_) => Failure::Internal,
            kind if kind.is_of_query() => Failure::BadData,
            _ => Failure::Execution,
        };
        Self::new(failure, error.to_string())
    }
}

impl Reply {
    /// The media type of every body.
    pub const CONTENT_TYPE: &str = "application/json";

    /// An answer whose data `write` writes, and what is noted of it.
    fn success(warnings: &[String], infos: &[String], write: impl FnOnce(&mut String)) -> Self {
        let mut body = "{\"status\":\"success\",\"data\":".to_owned();
        write(&mut body);
        for (name, notes) in [("warnings", warnings), ("infos", infos)] {
            if !notes.is_empty() {
                body.push_str(",\"");
                body.push_str(name);
                body.push_str("\":");
                list(&mut body, notes, |body, note| quote_into(body, note));
            }
        }
        body.push('}');
        Self {
            status: 200,
            body,
            cost: None,
        }
    }

    /// The same answer, which took `cost`.
    pub(super) const fn costing(mut self, cost: Cost) -> Self {
        self.cost = Some(cost);
        self
    }

    /// The answer `answer` to a query, with at most `limit` of its series.
    pub(super) fn answer(answer: Answer, limit: Option<usize>) -> Self {
        let Answer {
            mut value,
            mut warnings,
            infos,
            cost,
        } = answer;
        let most = limit.unwrap_or(usize::MAX);
        let more = match &mut value {
            Value::Vector(vector) => cut(vector, most),
            Value::Matrix(matrix) => cut(matrix, most),
            Value::Scalar(_) | Value::Text(..) => false,
        };
        if more {
            warnings.push(TRUNCATED.to_owned());
        }
        Self::success(&warnings, &infos, |body| {
            let kind = match &value {
                Value::Scalar(_) => "scalar",
                Value::Text(..) => "string",
                Value::Vector(_) => "vector",
                Value::Matrix(_) => "matrix",
            };
            body.push_str("{\"resultType\":\"");
            body.push_str(kind);
            body.push_str("\",\"result\":");
            written(body, &value);
            body.push('}');
        })
        .costing(cost)
    }

    /// The labels of each of `series`, `limit` of them at most.
    pub(super) fn series(series: &BTreeSet<Labels>, limit: Option<usize>) -> Self {
        Self::limited(series, limit, metric)
    }

    /// Each of `texts`, `limit` of them at most.
    pub(super) fn texts(texts: &BTreeSet<&str>, limit: Option<usize>) -> Self {
        Self::limited(texts, limit, |body, text| quote_into(body, text))
    }

    /// Each of `found`, `limit` of them at most, as `write` writes it.
    fn limited<T>(
        found: &BTreeSet<T>,
        limit: Option<usize>,
        write: impl Fn(&mut String, &T),
    ) -> Self {
        let most = limit.unwrap_or(usize::MAX);
        let mut warnings = Vec::new();
        if found.len() > most {
            warnings.push(TRUNCATED.to_owned());
        }
        Self::success(&warnings, &[], |body| {
            list(body, found.iter().take(most), write);
        })
    }

    /// What is `known` of at most `limit` metrics, `each` of each at most.
    pub(super) fn metadata(known: &[Metadata], limit: usize, each: usize) -> Self {
        let metrics = known.chunk_by(|one, other| one.metric == other.metric);
        Self::success(&[], &[], |body| {
            body.push('{');
            for (place, known) in metrics.take(limit).enumerate() {
                if place > 0 {
                    body.push(',');
                }
                let name = known.first().map_or("", |known| known.metric.as_str());
                quote_into(body, name);
                body.push(':');
                list(body, known.iter().take(each), |body, known| {
                    body.push_str("{\"type\":");
                    quote_into(body, known.metric_type.name());
                    body.push_str(",\"unit\":");
                    quote_into(body, &known.unit);
                    body.push_str(",\"help\":");
                    quote_into(body, &known.help);
                    body.push('}');
                });
            }
            body.push('}');
        })
    }
}

/// Cuts `found` to its first `most`, and whether there were more.
fn cut<T>(found: &mut Vec<T>, most: usize) -> bool {
    let more = found.len() > most;
    found.truncate(most);
    more
}

/// Writes `items` to `body` as a list, each as `write` writes it.
fn list<T>(body: &mut String, items: impl IntoIterator<Item = T>, write: impl Fn(&mut String, T)) {
    body.push('[');
    for (place, item) in items.into_iter().enumerate() {
        if place > 0 {
            body.push(',');
        }
        write(body, item);
    }
    body.push(']');
}

/// Writes `labels` to `body` as an object.
fn metric(body: &mut String, labels: &Labels) {
    body.push('{');
    for (place, (name, value)) in labels.iter().enumerate() {
        if place > 0 {
            body.push(',');
        }
        quote_into(body, name);
        body.push(':');
        quote_into(body, value);
    }
    body.push('}');
}

/// Writes a moment and `text` to `body`: a value is a text in JSON, which
/// has no word for what is no number.
fn pair(body: &mut String, at: i64, text: &str) {
    body.push('[');
    body.push_str(&number::seconds(at));
    body.push(',');
    quote_into(body, text);
    body.push(']');
}

/// Writes `sample` to `body`.
fn sample(body: &mut String, sample: &Sample) {
    pair(body, sample.at, &number::written(sample.value, PLAIN));
}

/// Writes `value` to `body`.
fn written(body: &mut String, value: &Value) {
    match value {
        Value::Scalar(scalar) => sample(body, scalar),
        Value::Text(at, text) => pair(body, *at, text),
        Value::Vector(vector) => list(body, vector, |body, (labels, value)| {
            body.push_str("{\"metric\":");
            metric(body, labels);
            body.push_str(",\"value\":");
            sample(body, value);
            body.push('}');
        }),
        Value::Matrix(matrix) => list(body, matrix, |body, series| {
            body.push_str("{\"metric\":");
            metric(body, &series.labels);
            body.push_str(",\"values\":");
            list(body, &series.samples, sample);
            body.push('}');
        }),
    }
}
