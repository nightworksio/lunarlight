//! What a request asks of a file: a range of it, and to be answered only
//! where the file is, or is not, the version the client holds.

use std::convert::Infallible;
use std::sync::Arc;

use http::Method;
use http::header::RANGE;
use lunarlight_http::conditional::{Conditions, Revision, Weighed};
use lunarlight_http::{Headers, range};

use crate::extract::Extract;
use crate::incoming::Incoming;
use crate::wiring::Wiring;

/// What a request asks of a file, for a handler to hand to
/// [`File::asked`](crate::File::asked): its `Range`, and the conditions it
/// is to be answered under, `If-Match`, `If-Unmodified-Since`,
/// `If-None-Match`, `If-Modified-Since` and `If-Range`.
///
/// It holds those headers alone, of a `GET` or a `HEAD`: the methods a
/// file is read with, and a range is defined for a `GET` only. They are
/// weighed when the file answers, against its length, its entity tag and
/// when it was last changed, by `lunarlight-http`'s
/// [`Conditions`].
#[derive(Debug, Clone, Default)]
pub struct FileAsked {
    /// What a request that reads asks; nothing for any other.
    held: Option<Reading>,
}

/// What a request that reads a file asks of it.
#[derive(Debug, Clone)]
struct Reading {
    method: lunarlight_http::Method,
    conditions: Conditions,
    range: Headers,
}

impl<C> Extract<C> for FileAsked {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        let method = match *incoming.method() {
            Method::GET => lunarlight_http::Method::Get,
            Method::HEAD => lunarlight_http::Method::Head,
            _ => return Ok(Self::default()),
        };
        let ranges = incoming.headers().get_all(RANGE).iter();
        let ranges = ranges.map(|value| (RANGE.as_str(), value.as_bytes()));
        let held = Reading {
            method,
            conditions: conditions(incoming),
            range: Headers::received_bytes(ranges),
        };
        Ok(Self { held: Some(held) })
    }
}

/// The conditions `incoming` is to be answered under.
pub(crate) fn conditions(incoming: &Incoming) -> Conditions {
    let method = incoming.method().as_str();
    Conditions::read(method, &Headers::from(incoming.headers()))
}

/// What a file answers a request's conditions with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Verdict {
    /// The file: the whole of it, or what the request's `Range` is
    /// answered with.
    Sent(range::Answer),
    /// A `304`: the client holds the version the file is.
    NotModified,
    /// A `412`: the file is not the version the request is for.
    Failed,
}

impl FileAsked {
    /// Whether it is a `HEAD` that asks, which is sent no byte of the file.
    pub(super) fn is_head(&self) -> bool {
        let method = self.held.as_ref().map(|asked| asked.method);
        method == Some(lunarlight_http::Method::Head)
    }

    /// What a file of `length` bytes whose version is `held` answers: what
    /// its conditions make of the version, and where they hold, the range a
    /// `GET` asks for, unless its `If-Range` names another version.
    pub(super) fn weigh(&self, held: &Revision, length: u64) -> Verdict {
        let Some(asked) = &self.held else {
            return Verdict::Sent(range::Answer::Whole);
        };
        match asked.conditions.weigh(Some(held)) {
            Weighed::Failed => Verdict::Failed,
            Weighed::NotModified => Verdict::NotModified,
            Weighed::Holds if asked.conditions.lets_a_part_of(held) => {
                Verdict::Sent(range::answer(asked.method, &asked.range, length))
            }
            Weighed::Holds => Verdict::Sent(range::Answer::Whole),
        }
    }
}

#[cfg(test)]
pub(super) mod tests;
