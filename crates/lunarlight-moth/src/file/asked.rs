//! What a request asks of a file: a range of it, and to be answered only
//! where the file is, or is not, the version the client holds.

use std::convert::Infallible;
use std::sync::Arc;

use http::Method;
use http::header::{
    HeaderName, IF_MATCH, IF_MODIFIED_SINCE, IF_NONE_MATCH, IF_RANGE, IF_UNMODIFIED_SINCE, RANGE,
};
use lunarlight_http::{Headers, http_date, range};

use super::tag::{Listed, Tag};
use crate::extract::Extract;
use crate::incoming::Incoming;
use crate::wiring::Wiring;

/// Whether `name` is a header a request asks something of a file with.
fn asks(name: &HeaderName) -> bool {
    [
        RANGE,
        IF_RANGE,
        IF_MATCH,
        IF_NONE_MATCH,
        IF_MODIFIED_SINCE,
        IF_UNMODIFIED_SINCE,
    ]
    .contains(name)
}

/// What a request asks of a file, for a handler to hand to
/// [`File::asked`](crate::File::asked): its `Range`, and the conditions it
/// is to be answered under, `If-Match`, `If-Unmodified-Since`,
/// `If-None-Match`, `If-Modified-Since` and `If-Range`.
///
/// It holds those headers alone, of a `GET` or a `HEAD`: the methods a
/// file is read with, and a range is defined for a `GET` only. They are
/// weighed when the file answers, against its length, its entity tag and
/// when it was last changed.
#[derive(Debug, Clone, Default)]
pub struct FileAsked {
    /// Whether a range may be answered, and the headers.
    held: Option<(bool, Headers)>,
}

impl<C> Extract<C> for FileAsked {
    type Refused = Infallible;

    fn wiring() -> Wiring {
        Wiring::nothing()
    }

    fn extract(incoming: &Incoming, _: &Arc<C>) -> Result<Self, Infallible> {
        let method = incoming.method();
        let held = (method == Method::GET || method == Method::HEAD).then(|| {
            let asking = incoming.headers().iter();
            let asking = asking.filter(|(name, _)| asks(name));
            let headers = asking.map(|(name, value)| (name.as_str(), value.as_bytes()));
            (method == Method::GET, Headers::received_bytes(headers))
        });
        Ok(Self { held })
    }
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
    /// What a file of `length` bytes whose entity tag is `tag`, last
    /// changed at the second `modified`, answers, in the order RFC 9110,
    /// section 13.2.2 weighs a request's conditions in.
    ///
    /// A condition that cannot be read holds, and one of a time holds for
    /// a file that has none. A list of tags that cannot be read still
    /// stands before the time that follows it in that order, which a
    /// request that carries both is not weighed by.
    pub(super) fn weigh(&self, tag: Option<&Tag>, modified: Option<u64>, length: u64) -> Verdict {
        let Some((get, headers)) = &self.held else {
            return Verdict::Sent(range::Answer::Whole);
        };
        let strongly = |named: &Tag| tag.is_some_and(|own| own.strongly(named));
        let weakly = |named: &Tag| tag.is_some_and(|own| own.weakly(named));
        // The file is the version the request is for: an `If-Match`, and
        // only without one an `If-Unmodified-Since`.
        let unmatched = match Named::of(headers, &IF_MATCH) {
            Named::These(listed) => !listed.names(strongly),
            Named::Unread => false,
            Named::Nothing => changed_after(date(headers, &IF_UNMODIFIED_SINCE), modified),
        };
        if unmatched {
            return Verdict::Failed;
        }
        // The client holds the version the file is: an `If-None-Match`,
        // and only without one an `If-Modified-Since`.
        let held = match Named::of(headers, &IF_NONE_MATCH) {
            Named::These(listed) => listed.names(weakly),
            Named::Unread => false,
            Named::Nothing => {
                let since = date(headers, &IF_MODIFIED_SINCE);
                since.is_some() && modified.is_some() && !changed_after(since, modified)
            }
        };
        if held {
            return Verdict::NotModified;
        }
        // A range is of the version the client holds a part of: an
        // `If-Range` names it by a strong tag, or by the very second it was
        // last changed at (section 13.1.5).
        let same = match all(headers, &IF_RANGE).as_slice() {
            [] => true,
            [named] => match Tag::read(named) {
                Some(named) => strongly(&named),
                None => modified.is_some() && second(named) == modified,
            },
            _ => false,
        };
        if *get && same {
            let method = lunarlight_http::Method::Get;
            return Verdict::Sent(range::answer(method, headers, length));
        }
        Verdict::Sent(range::Answer::Whole)
    }
}

/// Whether a file last changed at `modified` changed after `since`, where
/// both are known.
fn changed_after(since: Option<u64>, modified: Option<u64>) -> bool {
    matches!((since, modified), (Some(since), Some(modified)) if modified > since)
}

/// Each value `headers` hold of `name`, in order.
fn all(headers: &Headers, name: &HeaderName) -> Vec<String> {
    let values = headers.all(name.as_str());
    values
        .map(|value| value.expose().trim_matches([' ', '\t']).to_owned())
        .collect()
}

/// What a request names in a field of tags. The three are weighed apart:
/// a request without the field is weighed by the time that follows it, and
/// one whose field cannot be read is weighed by neither.
enum Named {
    /// The request holds no such field.
    Nothing,
    /// It holds one, which cannot be read.
    Unread,
    /// The versions it names.
    These(Listed),
}

impl Named {
    /// What `headers` name in `name`, a field several lines of which are
    /// one list.
    fn of(headers: &Headers, name: &HeaderName) -> Self {
        let values = all(headers, name);
        if values.is_empty() {
            return Self::Nothing;
        }
        Listed::read(&values.join(", ")).map_or(Self::Unread, Self::These)
    }
}

/// The second the one date `headers` hold as `name` names; nothing where
/// they hold none, more than one, or one that is no HTTP date.
fn date(headers: &Headers, name: &HeaderName) -> Option<u64> {
    match all(headers, name).as_slice() {
        [one] => second(one),
        _ => None,
    }
}

/// The second the HTTP date `text` names, counted from the start of 1970;
/// nothing where it is no date, or one before then.
fn second(text: &str) -> Option<u64> {
    u64::try_from(http_date(text)?.as_second()).ok()
}

#[cfg(test)]
pub(super) mod tests;
