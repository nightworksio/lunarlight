//! JSON Feed, 1.0 and 1.1, read from its JSON.
//!
//! A JSON Feed names itself by its `version`, an address at
//! `jsonfeed.org`. Its fields have one type each, and a field of another
//! type is read as missing, as a field an XML feed writes empty is: an
//! `id` written as a number is the one exception JSON Feed makes, and it
//! reads as it is written.

use lunarlight_json::{Object, Value};

use crate::error::{Error, Kind, from_json};
use crate::feed::{Draft, Entry, Feed, Format, Markup, Text};
use crate::link::{self, Bases, Written};
use crate::options::Options;
use crate::when::when;

/// What the `version` of every JSON Feed starts with.
const VERSION: &str = "https://jsonfeed.org/version/";

/// Reads `text`, which starts as JSON, as a feed.
pub(crate) fn read(text: &str, options: &Options) -> Result<Feed, Error> {
    let limits = lunarlight_json::Limits::default()
        .bytes(options.limits.most_bytes())
        .depth(options.limits.most_depth());
    let json = lunarlight_json::Options::new().limits(limits);
    let document = lunarlight_json::parse(text, &json).map_err(|error| from_json(error, text))?;
    let root = document.root();
    let feed = match root.value() {
        Value::Object(feed) if string(&feed, "version").is_some_and(|v| v.starts_with(VERSION)) => {
            feed
        }
        _ => return Err(Error::new(Kind::NotAFeed, text, root.span().start)),
    };
    let mut drafts = Vec::new();
    let items = feed.get("items").map(|items| items.value());
    if let Some(Value::Array(items)) = items {
        for item in items.items() {
            let Value::Object(item) = item.value() else {
                continue;
            };
            if drafts.len() >= options.entries {
                let kind = Kind::TooMany {
                    limit: options.entries,
                };
                return Err(Error::new(kind, text, item.node().span().start));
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
    })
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
