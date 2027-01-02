//! What a document says of an operation that is carried out once for each
//! `Idempotency-Key`: the header a request names its key in, and the kind
//! of each problem that comes of it, as Moth answers them.
//!
//! A problem of Moth's own is told by its `kind`. A status one of these is
//! answered on is answered with others too, so its `kind` is one of them or
//! any other text.

use lunarlight_http::Keyed;
pub(crate) use lunarlight_http::idempotency::HEADER;
use lunarlight_json::Node;

use crate::openapi::opened;

/// The member of a problem of Moth's own that says which it is.
pub(crate) const KIND: &str = "kind";

/// The kind of the problem a request with no key is answered with, where it
/// is to have one.
const MISSING: &str = "idempotency_key_missing";

/// The kinds of the problems a request is answered with for its key, by the
/// status of each, in the order of the statuses.
const REFUSED: [(u16, &[&str]); 6] = [
    (400, &[MISSING, "idempotency_key_unread"]),
    (403, &["idempotency_key_callerless"]),
    (
        409,
        &[
            "idempotency_key_busy",
            "idempotency_key_unsettled",
            "idempotency_key_unkept",
            "idempotency_key_broken",
        ],
    ),
    (422, &["idempotency_key_reused"]),
    (429, &["idempotency_key_full"]),
    (503, &["idempotency_key_unavailable"]),
];

/// Whether each request names a key, where a document says that the header
/// is `required`, or that it may be left out.
pub(crate) const fn asked(required: bool) -> Keyed {
    if required {
        Keyed::Required
    } else {
        Keyed::Optional
    }
}

/// Each status an operation asked with a key as `keyed` says is refused on
/// for it.
pub(crate) fn statuses(keyed: Option<Keyed>) -> impl Iterator<Item = u16> {
    let refused = REFUSED.iter().filter(move |_| keyed.is_some());
    refused.map(|(status, _)| *status)
}

/// The kinds of the problems an operation asked with a key as `keyed` says
/// is refused with on `status`: none where it is asked with none.
pub(crate) fn kinds(keyed: Option<Keyed>, status: u16) -> &'static [&'static str] {
    let on = REFUSED.iter().find(|(refused, _)| *refused == status);
    match (keyed, on) {
        (Some(Keyed::Required), Some((_, kinds))) => kinds,
        (Some(Keyed::Optional), Some((_, kinds))) => {
            kinds.strip_prefix(&[MISSING]).unwrap_or(kinds)
        }
        _ => &[],
    }
}

/// Whether `members`, those of a problem, say that it may be one a request
/// is refused with for its key.
pub(crate) fn refuses(members: Option<Node<'_>>) -> bool {
    let kind = members.and_then(|members| members.get(KIND.into()));
    let named = kind.map(opened).unwrap_or_default();
    named.iter().filter_map(Node::as_str).any(|kind| {
        let mut every = REFUSED.iter().flat_map(|(_, kinds)| *kinds);
        every.any(|known| *known == kind)
    })
}

#[cfg(test)]
mod tests;
