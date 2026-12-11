//! How long a service asks to wait, or that it refused for its rate limit,
//! where it says so in its answer's body.

use std::time::Duration;

use lunarlight_http::Response;
use lunarlight_json::{Node, Options, Step, Value, parse};

/// Where a service names, in the JSON body of an answer that refuses a
/// request, how long to wait before asking again: the member at a path of
/// keys, and the unit it counts in.
///
/// Some services say it there and not in `Retry-After`, in seconds or in
/// milliseconds, and some put it in an object of its own. A hint is how a
/// caller says which, for the service it speaks to:
///
/// ```
/// use std::time::Duration;
///
/// use lunarlight_http::{Headers, Response};
/// use lunarlight_pace::Hint;
///
/// let refused = Response::new(429, Headers::new(), r#"{"retry_after_ms": 2500}"#);
/// assert_eq!(
///     Hint::millis(["retry_after_ms"]).read(&refused),
///     Some(Duration::from_millis(2_500))
/// );
/// let nested = Response::new(429, Headers::new(), r#"{"parameters": {"retry_after": 3}}"#);
/// assert_eq!(
///     Hint::seconds(["parameters", "retry_after"]).read(&nested),
///     Some(Duration::from_secs(3))
/// );
/// ```
///
/// Some services refuse for their rate limit in the body alone, with a
/// status that says the request succeeded. A hint made by
/// [`rate_limited`](Self::rate_limited) says where such a service says so,
/// and the answer is then read as a `429` is: waited for as long as another
/// hint or `Retry-After` names, or until the limit resets where the
/// [`Retry`](crate::Retry) reads the [`reset`](crate::Retry::reset). Where
/// it names none of these, it is sent again after the wait the sender
/// chooses, as a failure of the server's own is.
///
/// The body is read within the default limits of `lunarlight-json`, so a
/// body larger than they allow names no wait and no refusal.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Hint {
    path: Vec<String>,
    reads: Reads,
}

/// What a hint reads at its path.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
enum Reads {
    /// A wait, as a number of this unit.
    Wait(Unit),
    /// A refusal for the rate limit, where this string stands there.
    Limited(String),
}

/// What a hint's number counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Unit {
    Seconds,
    Millis,
}

impl Hint {
    /// The number of seconds at `path`, a fraction allowed: `1.5`.
    #[must_use]
    pub fn seconds<K: Into<String>>(path: impl IntoIterator<Item = K>) -> Self {
        Self::new(path, Unit::Seconds)
    }

    /// The number of milliseconds at `path`: `2500`.
    #[must_use]
    pub fn millis<K: Into<String>>(path: impl IntoIterator<Item = K>) -> Self {
        Self::new(path, Unit::Millis)
    }

    /// An answer refused for the rate limit, whatever its status, where
    /// the string `value` stands at `path`. An array on the way is looked
    /// through, each of its items in turn, as a list of errors is:
    ///
    /// ```
    /// use lunarlight_http::{Headers, Response};
    /// use lunarlight_pace::Hint;
    ///
    /// // GitHub's GraphQL API answers `200` with its errors.
    /// let limited = Hint::rate_limited(["errors", "type"], "RATE_LIMITED");
    /// let body = r#"{"errors": [{"type": "RATE_LIMITED", "message": "API rate limit exceeded"}]}"#;
    /// assert!(limited.limits(&Response::new(200, Headers::new(), body)));
    /// assert_eq!(limited.read(&Response::new(200, Headers::new(), body)), None);
    /// ```
    ///
    /// It names no wait itself: the wait is another hint's, the answer's
    /// `Retry-After`, or when its rate-limit fields say the limit resets,
    /// and where it is none of these, the wait the sender chooses.
    #[must_use]
    pub fn rate_limited<K: Into<String>>(
        path: impl IntoIterator<Item = K>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            path: path.into_iter().map(Into::into).collect(),
            reads: Reads::Limited(value.into()),
        }
    }

    fn new<K: Into<String>>(path: impl IntoIterator<Item = K>, unit: Unit) -> Self {
        Self {
            path: path.into_iter().map(Into::into).collect(),
            reads: Reads::Wait(unit),
        }
    }

    /// The wait `response`'s body names where this hint says, or nothing
    /// where it has no body, the body is not JSON, what stands there is not
    /// a number of no less than nothing that a wait can hold, or the hint
    /// reads a refusal and not a wait.
    #[must_use]
    pub fn read(&self, response: &Response) -> Option<Duration> {
        let Reads::Wait(unit) = self.reads else {
            return None;
        };
        let body = std::str::from_utf8(response.body.as_deref()?).ok()?;
        let document = parse(body, &Options::new()).ok()?;
        let path: Vec<Step<'_>> = self.path.iter().map(|key| Step::Key(key)).collect();
        let Value::Number(number) = document.find(&path)?.value() else {
            return None;
        };
        // A whole number of milliseconds is taken exactly, as a float would
        // not always give it.
        if let (Unit::Millis, Ok(millis)) = (unit, number.parse::<u64>()) {
            return Some(Duration::from_millis(millis));
        }
        let number: f64 = number.parse().ok()?;
        let seconds = match unit {
            Unit::Seconds => number,
            Unit::Millis => number / 1000.0,
        };
        Duration::try_from_secs_f64(seconds).ok()
    }

    /// Whether `response`'s body says, where this hint says, that it was
    /// refused for the rate limit: never where the hint reads a wait, the
    /// answer has no body, or the body is not JSON.
    #[must_use]
    pub fn limits(&self, response: &Response) -> bool {
        let Reads::Limited(value) = &self.reads else {
            return false;
        };
        let Some(body) = response
            .body
            .as_deref()
            .and_then(|body| std::str::from_utf8(body).ok())
        else {
            return false;
        };
        parse(body, &Options::new())
            .is_ok_and(|document| stands(document.root(), &self.path, value))
    }
}

/// Whether the string `value` stands at `path` below `node`, looking
/// through each array on the way.
fn stands(node: Node<'_>, path: &[String], value: &str) -> bool {
    match (node.value(), path.split_first()) {
        (Value::Array(items), _) => items.items().any(|item| stands(item, path, value)),
        (Value::Object(members), Some((key, rest))) => members
            .get(key)
            .is_some_and(|member| stands(member, rest, value)),
        (Value::String(text), None) => text == value,
        _ => false,
    }
}

#[cfg(test)]
mod tests;
