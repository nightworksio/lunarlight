//! What a request to the API asks, as Prometheus reads it.

use std::borrow::Cow;
use std::time::Duration;

use lunarlight_clock::Timestamp;
use lunarlight_exposition::number;
use lunarlight_http::form::{Form, FormError, Limits};
use lunarlight_number::whole;

use super::reply::{Failed, Failure};
use crate::word::duration;

/// The parameters of a request.
pub(super) struct Request {
    /// Those of its form, and then those of its address: the first of one
    /// name is the one that counts.
    held: [Form; 2],
}

impl Request {
    /// The parameters of the query `query` and the form `form`.
    pub(super) fn read(query: &str, form: &[u8]) -> Result<Self, Failed> {
        let read = |written| {
            Form::read(written, Limits::new()).map_err(|error: FormError| {
                Failed::new(
                    Failure::BadData,
                    format!("error parsing form values: {error}"),
                )
            })
        };
        Ok(Self {
            held: [read(form)?, read(query.as_bytes())?],
        })
    }

    /// Every value of the parameter `name`.
    pub(super) fn all<'r>(&'r self, name: &'r str) -> impl Iterator<Item = &'r str> {
        self.held
            .iter()
            .flat_map(move |form| form.all(name))
            .map(|value| value.expose().as_str())
    }

    /// The first value of the parameter `name`, empty where there is none.
    pub(super) fn text<'r>(&'r self, name: &'r str) -> &'r str {
        self.all(name).next().unwrap_or_default()
    }

    /// The most answers asked for; none where there is no such bound.
    pub(super) fn limit(&self) -> Result<Option<usize>, Failed> {
        let written = self.text("limit");
        if written.is_empty() {
            return Ok(None);
        }
        let limit: usize = written
            .parse()
            .map_err(|_| Failed::parameter("limit", &"it has to be a whole number, or none"))?;
        Ok(Some(limit).filter(|limit| *limit > 0))
    }

    /// The whole number the parameter `name` is, or one below none where it
    /// is not given.
    pub(super) fn whole(&self, name: &str) -> Result<i64, Failed> {
        let written = self.text(name);
        if written.is_empty() {
            return Ok(-1);
        }
        written
            .parse()
            .map_err(|_| Failed::new(Failure::BadData, format!("{name} must be a number")))
    }

    /// The moment the parameter `name` is, in milliseconds, or `otherwise`
    /// where it is not given.
    pub(super) fn time(&self, name: &str, otherwise: i64) -> Result<i64, Failed> {
        if self.text(name).is_empty() {
            return Ok(otherwise);
        }
        self.needed_time(name)
    }

    /// The moment the parameter `name` is, which has to be given.
    pub(super) fn needed_time(&self, name: &str) -> Result<i64, Failed> {
        moment(self.text(name))
            .ok_or_else(|| Failed::parameter(name, &"cannot parse it to a valid timestamp"))
    }

    /// The length of time the parameter `name` is, in milliseconds.
    fn length(&self, name: &str) -> Result<i64, Failed> {
        length(self.text(name))
            .ok_or_else(|| Failed::parameter(name, &"cannot parse it to a valid duration"))
    }

    /// The time between two steps, one millisecond at least.
    pub(super) fn step(&self) -> Result<i64, Failed> {
        let step = self.length("step")?;
        if step <= 0 {
            let why = "zero or negative query resolution step widths are not accepted. Try a \
                       positive integer";
            return Err(Failed::parameter("step", &why));
        }
        Ok(step)
    }

    /// The length of time the parameter `name` is, where it is given and
    /// more than none.
    pub(super) fn positive(&self, name: &str) -> Result<Option<Duration>, Failed> {
        if self.text(name).is_empty() {
            return Ok(None);
        }
        let length = u64::try_from(self.length(name)?).unwrap_or(0);
        Ok(Some(Duration::from_millis(length)).filter(|length| !length.is_zero()))
    }
}

/// The moment `written` is: seconds since 1970, or a date in RFC 3339.
fn moment(written: &str) -> Option<i64> {
    if let Some(seconds) = number::read(written) {
        return whole((seconds * 1000.0).round());
    }
    // The reader takes more than RFC 3339 has: a space for the `T`, and the
    // name of a time zone after it.
    if written.as_bytes().get(10) != Some(&b'T') || written.contains('[') {
        return None;
    }
    let moment: Timestamp = written.parse().ok()?;
    Some(moment.as_millisecond())
}

/// The length of time `written` is: seconds, or a length as a query writes
/// one.
fn length(written: &str) -> Option<i64> {
    match number::read(written) {
        Some(seconds) => number::milliseconds(seconds),
        None => duration(written),
    }
}

/// The label `name` is in an address, where one that is not made of plain
/// letters is escaped: `U__` before it, `__` for each `_`, and `_2e_` for a
/// character by its number. One that is not escaped so is itself.
pub(super) fn unescaped(name: &str) -> Cow<'_, str> {
    name.strip_prefix("U__")
        .and_then(|escaped| written_out(escaped, name.len()))
        .map_or(Cow::Borrowed(name), Cow::Owned)
}

/// `escaped`, at most `bytes` long, with its escapes read; none where one of
/// them is none.
fn written_out(escaped: &str, bytes: usize) -> Option<String> {
    let mut written = String::with_capacity(bytes);
    let mut rest = escaped;
    while let Some((plain, after)) = rest.split_once('_') {
        written.push_str(plain);
        let (number, left) = after.split_once('_')?;
        if number.is_empty() {
            written.push('_');
        } else {
            // Prometheus reads five digits at most.
            let digits = number.len() <= 5 && number.bytes().all(|byte| byte.is_ascii_hexdigit());
            let number = u32::from_str_radix(number, 16).ok().filter(|_| digits)?;
            written.push(char::from_u32(number)?);
        }
        rest = left;
    }
    written.push_str(rest);
    Some(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moment_is_seconds_or_a_date() {
        for (written, at) in [
            ("0", 0),
            ("1.5", 1_500),
            ("1435781430.781", 1_435_781_430_781),
            ("-1.0006", -1_001),
            ("2015-07-01T20:10:30.781Z", 1_435_781_430_781),
            ("2015-07-01T22:10:30+02:00", 1_435_781_430_000),
        ] {
            assert_eq!(moment(written), Some(at), "{written}");
        }
        for written in [
            "",
            "now",
            "NaN",
            "Inf",
            "1e300",
            "2015-07-01",
            "2015-07-01 20:10:30Z",
            "2015-07-01T20:10:30+00:00[UTC]",
        ] {
            assert_eq!(moment(written), None, "{written}");
        }
    }

    #[test]
    fn a_length_is_seconds_or_a_length_as_a_query_has_it() {
        for (written, long) in [
            ("15", Some(15_000)),
            ("0.5", Some(500)),
            ("-1", Some(-1_000)),
            ("1m30s", Some(90_000)),
            ("", None),
            ("NaN", None),
            ("1x", None),
        ] {
            assert_eq!(length(written), long, "{written}");
        }
    }

    #[test]
    fn a_name_is_escaped_as_prometheus_escapes_one() {
        for (name, found) in [
            ("job", "job"),
            ("U__job", "job"),
            ("U__a_2e_b", "a.b"),
            ("U__a__b", "a_b"),
            ("U___1f600_", "\u{1f600}"),
            ("U__a_2E_", "a."),
            ("U__a_b", "U__a_b"),
            ("U__a_zz_b", "U__a_zz_b"),
            ("U__a_+2_b", "U__a_+2_b"),
            ("U__a_01f600_", "U__a_01f600_"),
            ("U__a_d800_", "U__a_d800_"),
            ("U__", ""),
        ] {
            assert_eq!(unescaped(name), found, "{name}");
        }
    }
}
