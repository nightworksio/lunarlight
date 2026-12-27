//! The bodies of a notice passed on by something else: an Apprise API and a
//! plain webhook.

use lunarlight_json::New;

use super::{BREAK, footer, parted};
use crate::target::Target;
use crate::thread::{Head, Text};

/// A notice for an Apprise API: its title for the first, its message in
/// Markdown, what it tells of and whom it is for, where the target says
/// (<https://github.com/caronc/apprise-api#persistent-stateful-storage-solution>).
/// Several tags parted by `,` reach the services that have any of them.
pub(super) fn apprise(target: &Target, head: &Head, message: &str, first: bool) -> String {
    let tags = target.tags.join(",");
    let mut members = Vec::new();
    if first {
        members.push(("title", New::String(&head.plain)));
    }
    members.push(("body", New::String(message)));
    members.push(("format", New::String("markdown")));
    if let Some(tone) = target.tone {
        members.push(("type", New::String(tone.name())));
    }
    if !tags.is_empty() {
        members.push(("tag", New::String(&tags)));
    }
    New::Object(members).compact()
}

/// A post as a plain webhook is sent it: its text, and for the first its
/// title before it and its link, its time, its marker and its route after
/// it, each where the post has one.
pub(super) fn webhook(head: &Head, part: &Text, first: bool) -> String {
    let text = parted(&[part.body(), footer(head, first)], BREAK);
    let time = head.time.map(|at| at.to_string());
    let mut members = Vec::new();
    if !first {
        members.push(("text", New::String(&text)));
        return New::Object(members).compact();
    }
    members.push(("title", New::String(&head.plain)));
    members.push(("text", New::String(&text)));
    let link = head.link.as_ref().map(|(url, _)| url);
    for (name, value) in [
        ("link", link),
        ("time", time.as_ref()),
        ("marker", head.marker.as_ref()),
        ("route", head.route.as_ref()),
    ] {
        if let Some(value) = value {
            members.push((name, New::String(value)));
        }
    }
    New::Object(members).compact()
}

#[cfg(test)]
mod tests;
