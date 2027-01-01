//! The messages of a page, each read apart from the others.
//!
//! A page of a Matrix room's history holds what every member wrote, and a
//! page of a Gotify server's what every application posted, whose extras are
//! any JSON at all. Neither bounds how deep one nests, and a page asked for
//! again is the same page: read as one document, a single message nested past
//! the bound would hide every older one, and an application that finds its
//! posts by reading back would never find them. So each is read by itself,
//! and one that cannot be read is passed over and counted.
//!
//! Slack, Discord and Mastodon write every member of a message themselves, so
//! their pages are read as they are.

use std::borrow::Cow;

use lunarlight_json::{Node, Value};

use super::{MOST_PAGE_DEPTH, Page};
use crate::members::items;
use crate::sifted::{Step, sifted};
use crate::vendor::Vendor;

/// `body`, a page of `vendor`'s history, each message that cannot be read
/// taken out of it, where the vendor bounds not how deep one nests. None
/// where what is around the messages is not JSON.
pub(super) fn apart(vendor: Vendor, body: &[u8]) -> Option<Cow<'_, [u8]>> {
    let (list, beside): (_, &[&str]) = match vendor {
        Vendor::Matrix => ("chunk", &[]),
        Vendor::Gotify => ("messages", &["paging"]),
        _ => return Some(Cow::Borrowed(body)),
    };
    sifted(body, MOST_PAGE_DEPTH, &[Step::Named(list)], beside).map(Cow::Owned)
}

impl Page {
    /// How many messages of it could not be read and are passed over: a
    /// Matrix event or a Gotify notice nested deeper than is read, with a
    /// member named twice, or that is no object in JSON. Whoever may write
    /// in a room may send one, so it costs no other message of the page; the
    /// account's own are never among them, as no post is written so.
    #[must_use]
    pub const fn unreadable(&self) -> usize {
        self.unreadable
    }

    /// The page, which passes over each message of `list` that was not read.
    pub(super) fn passing_over(self, list: &Node<'_>) -> Self {
        let unreadable = items(list).map_or(0, |messages| {
            messages
                .filter(|message| !matches!(message.value(), Value::Object(_)))
                .count()
        });
        Self { unreadable, ..self }
    }
}

#[cfg(test)]
mod tests;
