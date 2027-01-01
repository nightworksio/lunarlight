//! JSON Feed, 1.0 and 1.1, read from its JSON.
//!
//! A JSON Feed names itself by its `version`, an address at
//! `jsonfeed.org`. Its fields have one type each, and a field of another
//! type is read as missing, as a field an XML feed writes empty is: an
//! `id` written as a number is the one exception JSON Feed makes, and it
//! reads as it is written.

use lunarlight_json::{Document, Node, Object, Value};

use crate::error::{Error, Kind, from_json};
use crate::feed::{Draft, Entry, Feed, Format, Markup, Text};
use crate::link::{self, Bases, Written};
use crate::options::{Limits, Options};
use crate::when::when;

/// What the `version` of every JSON Feed starts with.
const VERSION: &str = "https://jsonfeed.org/version/";

/// The object of a JSON Feed and its list of items, which are around each of
/// its entries.
const AROUND: usize = 2;

/// Reads `text`, which starts as JSON, as a feed.
pub(crate) fn read(text: &str, options: &Options) -> Result<Feed, Error> {
    let most = options.limits.most_depth();
    let (document, deep) = match parse(text, options.limits, most) {
        Ok(document) => (document, false),
        Err(error) => (around(text, options.limits, error)?, true),
    };
    let root = document.root();
    let feed = match root.value() {
        Value::Object(feed) if string(&feed, "version").is_some_and(|v| v.starts_with(VERSION)) => {
            feed
        }
        _ => return Err(Error::new(Kind::NotAFeed, text, root.span().start)),
    };
    let mut drafts = Vec::new();
    let mut unreadable = 0_usize;
    let items = feed.get("items").map(|items| items.value());
    if let Some(Value::Array(items)) = items {
        for item in items.items() {
            let Value::Object(item) = item.value() else {
                continue;
            };
            if drafts.len().saturating_add(unreadable) >= options.entries {
                let kind = Kind::TooMany {
                    limit: options.entries,
                };
                return Err(Error::new(kind, text, item.node().span().start));
            }
            let within = most.saturating_sub(AROUND);
            if deep && parse(item.node().raw(), options.limits, within).is_err() {
                unreadable = unreadable.saturating_add(1);
                continue;
            }
            drafts.push(draft(&item));
        }
    }
    let base = link::document(options.address.as_ref(), string(&feed, "feed_url"));
    let resolved = Bases::default().resolve(base);
    Ok(Feed {
        format: Format::Json,
        title: string(&feed, "title").and_then(|title| Text::of(Markup::Plain, title, true)),
        link: string(&feed, "home_page_url")
            .and_then(|link| Written::new(link, None))
            .and_then(|link| resolved.link(&link)),
        next: string(&feed, "next_url")
            .and_then(|next| Written::new(next, None))
            .and_then(|next| resolved.link(&next)),
        entries: drafts
            .into_iter()
            .map(|draft| draft.finish(&resolved))
            .collect(),
        unreadable,
    })
}

/// `text` read as JSON, `depth` deep.
fn parse(text: &str, limits: Limits, depth: usize) -> Result<Document<'_>, lunarlight_json::Error> {
    let limits = lunarlight_json::Limits::default()
        .bytes(limits.most_bytes())
        .depth(depth);
    lunarlight_json::parse(text, &lunarlight_json::Options::new().limits(limits))
}

/// `text`, which `refused` was read no further than, read however deep its
/// entries nest: one entry's is its author's, and costs no other entry. The
/// reader makes no call for a level, so none costs the stack anything.
///
/// # Errors
///
/// `refused`, where it is not of the depth or what nests too deep is around
/// the entries or a list of them alone, and the refusal of a text that is not
/// whole past it.
fn around(
    text: &str,
    limits: Limits,
    refused: lunarlight_json::Error,
) -> Result<Document<'_>, Error> {
    let most = limits.most_depth();
    let refused = from_json(refused, text);
    if !matches!(refused.reason(), Kind::TooDeep { .. }) || most <= AROUND {
        return Err(refused);
    }
    let document = parse(text, limits, usize::MAX).map_err(|error| from_json(error, text))?;
    let root = document.root();
    let items = root.get("items".into()).map(|items| items.span());
    let within = |node: &Node<'_>| parse(node.raw(), limits, most.saturating_sub(1)).is_ok();
    let held = root.children().all(|member| {
        let listed = Some(member.span()) == items && matches!(member.value(), Value::Array(_));
        listed || within(&member)
    });
    if held { Ok(document) } else { Err(refused) }
}

/// The entry `item` is, with its link as it is written.
///
/// Its full text is its HTML, or else its plain text: JSON Feed lets an
/// item have both, the same text in two forms.
fn draft(item: &Object<'_>) -> Draft {
    let text =
        |key, markup, title| string(item, key).and_then(|value| Text::of(markup, value, title));
    let id = item.get("id").and_then(|id| match id.value() {
        Value::String(id) | Value::Number(id) => Some(id.trim_ascii()),
        Value::Null | Value::Bool(_) | Value::Array(_) | Value::Object(_) => None,
    });
    Draft {
        entry: Entry {
            id: id.filter(|id| !id.is_empty()).map(str::to_owned),
            link: None,
            written_link: None,
            title: text("title", Markup::Plain, true),
            summary: text("summary", Markup::Plain, false),
            content: text("content_html", Markup::Html, false)
                .or_else(|| text("content_text", Markup::Plain, false)),
            published: string(item, "date_published").and_then(when),
            updated: string(item, "date_modified").and_then(when),
        },
        link: string(item, "url").and_then(|url| Written::new(url, None)),
    }
}

/// The string the member `key` of `object` holds, if it holds one.
fn string<'a>(object: &Object<'a>, key: &str) -> Option<&'a str> {
    object.get(key).and_then(|node| node.as_str())
}

#[cfg(test)]
mod tests;
