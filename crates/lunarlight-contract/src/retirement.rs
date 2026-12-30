//! When an operation goes, as a document says it: `deprecated`, which any
//! tool reads, and beside it the day and what follows, in
//! `x-retirement`, as `OpenAPI` has a word for neither.

use lunarlight_http::Retirement;
use lunarlight_json::{New, Node};

/// The member of an operation that says since when it is deprecated, when
/// it goes, what follows it and where the change is explained.
pub(crate) const RETIREMENT: &str = "x-retirement";

/// The member of an operation by which `OpenAPI` says it is going.
pub(crate) const DEPRECATED: &str = "deprecated";

/// What a document says of a retirement, each a member and its text, written
/// once for the operation's tree to borrow.
pub(crate) fn members(retirement: &Retirement) -> Vec<(&'static str, String)> {
    let texts = [
        ("since", Some(retirement.since().to_string())),
        ("sunset", retirement.sunset().map(|at| at.to_string())),
        ("successor", retirement.successor().map(str::to_owned)),
        (
            "documentation",
            retirement.documentation().map(str::to_owned),
        ),
    ];
    texts
        .into_iter()
        .filter_map(|(key, text)| text.map(|text| (key, text)))
        .collect()
}

/// The members of an operation that say it is going, as `members` say.
pub(crate) fn written<'a>(members: &'a [(&'static str, String)]) -> [(&'a str, New<'a>); 2] {
    let texts = members
        .iter()
        .map(|(key, text)| (*key, New::String(text)))
        .collect();
    [
        (DEPRECATED, New::Bool(true)),
        (RETIREMENT, New::Object(texts)),
    ]
}

/// The retirement `node` writes, a member [`RETIREMENT`] of an operation:
/// none where it is not one this crate writes.
pub(crate) fn read(node: Node<'_>) -> Option<Retirement> {
    let text = |key: &str| {
        let held = node.get(key.into());
        held.map(|held| held.as_str().ok_or(())).transpose()
    };
    let since = text("since").ok()??;
    let retirement = Retirement::read(since, text("sunset").ok()?).ok()?;
    let retirement = match text("successor").ok()? {
        Some(target) => retirement.followed_by(target).ok()?,
        None => retirement,
    };
    match text("documentation").ok()? {
        Some(target) => retirement.explained_at(target).ok(),
        None => Some(retirement),
    }
}

#[cfg(test)]
mod tests;
