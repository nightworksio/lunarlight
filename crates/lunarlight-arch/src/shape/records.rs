//! A record a component hands over may be given a field without breaking
//! whoever reads it, so a public struct with a named public field is
//! `#[non_exhaustive]`, as every public error is. Those that others write
//! out as they stand are listed in `WRITTEN`, and to add a field to one of
//! them is a breaking change.
//!
//! A struct of unnamed fields is no record. `Json(pub T)` wraps one value
//! and gains no second, and a handler takes it apart by its pattern,
//! `Json(order)`, which the attribute would forbid it.

use proc_macro2::Delimiter;

use crate::source::{Finding, Rule, group, is_ident};

use super::Item;

/// The structs that are written out by name of every field, by their
/// component: what an adapter answers a port with, and what a caller sets
/// field by field.
pub(super) const WRITTEN: &[(&str, &str)] = &[
    ("activitypub", "Delivery"),
    ("activitypub", "NodeInfo"),
    ("activitypub", "Rules"),
    ("activitypub", "Software"),
    ("activitypub", "Usage"),
    ("aws", "Credentials"),
    ("aws", "Rules"),
    ("backoff", "Backoff"),
    ("backoff", "Trip"),
    ("browser", "Exposed"),
    ("browser", "Rect"),
    ("crypto", "Sealing"),
    ("daemon", "Known"),
    ("daemon", "Ran"),
    ("daemon", "State"),
    ("directive", "Comment"),
    ("doctor", "ExitCodes"),
    ("dom", "NotCopied"),
    ("egress", "Policy"),
    ("egress", "Roots"),
    ("egress-tokio", "TunnelBounds"),
    ("files", "Unfinished"),
    ("files", "Version"),
    ("files-s3", "Bucket"),
    ("http", "InnerList"),
    ("http", "Item"),
    ("http", "Request"),
    ("http", "Response"),
    ("lines", "Position"),
    ("llm", "Usage"),
    ("llm-spin", "Sampling"),
    ("merge", "Conflict"),
    ("merge", "Merged"),
    ("merge", "TextMerge"),
    ("messageformat", "Formatted"),
    ("messageformat", "Input"),
    ("messageformat", "Resolved"),
    ("messageformat", "Selection"),
    ("moth", "Sent"),
    ("moth", "Told"),
    ("moth-hyper", "Background"),
    ("moth-hyper", "Jobs"),
    ("moth-hyper", "Kept"),
    ("moth-hyper", "Notes"),
    ("moth-hyper", "Terms"),
    ("native", "Accepting"),
    ("native", "Identity"),
    ("native", "Roots"),
    ("pace", "Retry"),
    ("pace", "Tries"),
    ("parts", "Attribute"),
    ("parts", "Copying"),
    ("parts", "Mark"),
    ("parts", "Pressed"),
    ("parts", "View"),
    ("problem", "Declaration"),
    ("problem", "Retry"),
    ("promql", "Sample"),
    ("promql", "Series"),
    ("prose", "Thresholds"),
    ("queue", "Polled"),
    ("queue", "Relayed"),
    ("shots", "Host"),
    ("signature", "Bounds"),
    ("signature", "Demands"),
    ("signature", "Options"),
    ("signature", "Request"),
    ("signin", "FactorPorts"),
    ("signin", "KeyPorts"),
    ("signin", "LinkPorts"),
    ("socket", "Dial"),
    ("socket", "Handshake"),
    ("statement", "Options"),
    ("store", "Answer"),
    ("store", "Column"),
    ("store", "Listed"),
    ("store", "Page"),
    ("store", "Pair"),
    ("store", "Stamped"),
    ("store", "Statement"),
    ("store", "Swept"),
    ("store", "Versioned"),
    ("store", "Window"),
    ("store-dynamodb", "Table"),
    ("store-fastly-kv", "Item"),
    ("store-fastly-kv", "Layout"),
    ("store-forge", "Moving"),
    ("store-postgres", "Options"),
    ("store-postgres-dialect", "Reported"),
    ("store-spin", "Answered"),
    ("store-spin", "Returned"),
    ("tar", "Owner"),
    ("testkit", "Reading"),
    ("trace", "Counted"),
    ("webhook-sender", "Ran"),
    ("webhook-sender", "Rule"),
];

/// Every public struct with a named public field that is not
/// `#[non_exhaustive]`. One named in `written` is passed over.
///
/// Not seen: a struct a macro declares.
pub(super) fn findings(all: &[Item], written: &[&str]) -> Vec<Finding> {
    all.iter()
        .filter(|item| item.keyword == "struct" && item.public && !item.non_exhaustive)
        .filter(|item| !written.contains(&item.name.as_str()) && shows(item))
        .map(|item| {
            item.finding(Rule::Records, format!(
                "`{}` has a named public field and is not `#[non_exhaustive]`, so a field added to it breaks its readers; mark it, or keep its fields private",
                item.name
            ))
        })
        .collect()
}

/// Whether a struct has a named field that is `pub` and nothing narrower.
fn shows(item: &Item) -> bool {
    let body = item
        .tokens
        .iter()
        .find_map(|tree| group(Some(tree), Delimiter::Brace))
        .unwrap_or_default();
    body.iter().enumerate().any(|(at, tree)| {
        is_ident(Some(tree), "pub") && group(body.get(at + 1), Delimiter::Parenthesis).is_none()
    })
}

#[cfg(test)]
mod tests;
