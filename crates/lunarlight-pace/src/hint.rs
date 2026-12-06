//! How long a service asks to wait, where it says so in its answer's body.

use std::time::Duration;

use lunarlight_http::Response;
use lunarlight_json::{Options, Step, Value, parse};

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
/// The body is read within the default limits of `lunarlight-json`, so a
/// body larger than they allow names no wait.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Hint {
    path: Vec<String>,
    unit: Unit,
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

    fn new<K: Into<String>>(path: impl IntoIterator<Item = K>, unit: Unit) -> Self {
        Self {
            path: path.into_iter().map(Into::into).collect(),
            unit,
        }
    }

    /// The wait `response`'s body names where this hint says, or nothing
    /// where it has no body, the body is not JSON, or what stands there is
    /// not a number of no less than nothing that a wait can hold.
    #[must_use]
    pub fn read(&self, response: &Response) -> Option<Duration> {
        let body = std::str::from_utf8(response.body.as_deref()?).ok()?;
        let document = parse(body, &Options::new()).ok()?;
        let path: Vec<Step<'_>> = self.path.iter().map(|key| Step::Key(key)).collect();
        let Value::Number(number) = document.find(&path)?.value() else {
            return None;
        };
        // A whole number of milliseconds is taken exactly, as a float would
        // not always give it.
        if let (Unit::Millis, Ok(millis)) = (self.unit, number.parse::<u64>()) {
            return Some(Duration::from_millis(millis));
        }
        let number: f64 = number.parse().ok()?;
        let seconds = match self.unit {
            Unit::Seconds => number,
            Unit::Millis => number / 1000.0,
        };
        Duration::try_from_secs_f64(seconds).ok()
    }
}

#[cfg(test)]
mod tests;
