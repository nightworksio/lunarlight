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

use lunarlight_http::Response;
use lunarlight_json::{Itemised, Limits, Node, Options, Toward};

use super::{Account, Back, Cursor, MOST_PAGE_DEPTH, Page};
use crate::error::Error;
use crate::members::list_at;
use crate::target::Target;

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
}

impl Target {
    /// The messages of `account` on the page `response`, read back from
    /// `back`, each message of its list `list` by itself, and the page after
    /// it as `next` reads it from what is around the messages, the member
    /// `beside` among it.
    pub(super) fn page_apart(
        &self,
        back: Back<'_>,
        account: &Account,
        response: &Response,
        (list, beside): (&str, &[&str]),
        next: impl FnOnce(&Node<'_>) -> Option<Option<Cursor>>,
    ) -> Result<Page, Error> {
        let body = self.page_body(response)?;
        let read = || {
            let limits = Limits::default().bytes(body.len()).depth(MOST_PAGE_DEPTH);
            let options = Options::new().limits(limits);
            let page = Itemised::of(body, &options, &[Toward::Named(list)], beside).ok()?;
            let outer = page.outer().ok()?;
            let root = outer.root();
            let (mut found, mut unreadable) = (Vec::new(), 0_usize);
            for message in list_at(&root, list)? {
                match page.item(&message).and_then(|item| item.read().ok()) {
                    Some(read) => found.extend(self.found(back, account, &read.root())),
                    None => unreadable = unreadable.saturating_add(1),
                }
            }
            Some(Page {
                unreadable,
                ..Page::of(found, next(&root)?)
            })
        };
        read().ok_or_else(|| self.unlisted(response))
    }
}

#[cfg(test)]
mod tests;
