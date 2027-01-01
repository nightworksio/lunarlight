//! An ntfy topic's notices read back.
//!
//! ntfy keeps a topic's notices for a while, twelve hours unless the server
//! says otherwise, and gives all it keeps at once, oldest first, a line of
//! JSON each (<https://docs.ntfy.sh/subscribe/api/#poll-for-messages>). None
//! says who posted it, so a post is told from another's by its marker alone,
//! on the link its notice opens.

use std::collections::HashSet;

use lunarlight_http::{Method, Request, Response};
use lunarlight_json::{Limits, Node, Options, parse_unique};
use lunarlight_secret::{Secret, SecretText};

use super::{Account, Cursor, Found, MOST_PAGE_DEPTH, Page, owned_mark, text_at};
use crate::act::escaped;
use crate::answer::{Posted, shaped};
use crate::error::{Error, Kind};
use crate::target::{Target, Way};
use crate::vendor::Vendor;

/// The most bytes of an ntfy topic's notices that are read: a server gives
/// the newest that hold 10 MB of what was posted, and the rest is for the
/// JSON around it (<https://docs.ntfy.sh/subscribe/api/#replay-limits>). A
/// longer answer is refused rather than read in part.
pub const MOST_TOPIC_BYTES: usize = 16 * 1024 * 1024;

/// The header a server says it left older notices out by (same page).
const TRUNCATED: &str = "X-Messages-Truncated";

impl Account {
    /// The account of an ntfy topic, which names nobody: a notice does not
    /// say who posted it, so [`history`](Target::history) finds every notice
    /// in the topic, and an application knows its own by their
    /// [`marker`](Found::marker).
    ///
    /// The topic is given whole, as one page with none after it. A
    /// [`Cursor`] of a notice's id asks for what was posted after that one
    /// alone, which is how a topic is read again and again: each page asked
    /// for whole counts against the bandwidth a server allows.
    #[must_use]
    pub const fn of_topic() -> Self {
        Self::unnamed(Vendor::Ntfy)
    }
}

impl Page {
    /// Whether the vendor held older messages back, and named no page that
    /// has them: an ntfy topic of more than a server gives at once.
    #[must_use]
    pub const fn truncated(&self) -> bool {
        self.truncated
    }
}

impl Target {
    /// The server and the topic it reads back, where it is an ntfy topic.
    pub(super) fn topic(&self) -> Option<(&str, &Secret<String>)> {
        match (&self.way, self.vendor) {
            (Way::Topic { base, topic, .. }, Vendor::Ntfy) => Some((base, topic)),
            _ => None,
        }
    }

    /// The request for what the server at `base` keeps of `topic`, after the
    /// notice `cursor` names where there is one. The URL holds the topic as
    /// the secret it is.
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where `account` is another vendor's.
    pub(super) fn topic_history(
        &self,
        account: &Account,
        base: &str,
        topic: &Secret<String>,
        cursor: Option<&Cursor>,
    ) -> Result<Request, Error> {
        self.of_ntfy(account)?;
        let since = cursor.map_or_else(|| "all".to_owned(), |after| escaped(after.as_str()));
        let url = SecretText::plain(format!("{base}/"))
            .and_secret(topic.clone())
            .and(format!("/json?poll=1&since={since}"));
        let request = self.authorized(Request::new(Method::Get, url));
        Ok(self.identify(request).at_most(MOST_TOPIC_BYTES))
    }

    /// The notices `response` holds, newest first. One deleted since is
    /// left out, and so is every line that is no notice.
    ///
    /// # Errors
    ///
    /// As [`read_history`](Self::read_history).
    pub(super) fn read_topic(&self, account: &Account, response: &Response) -> Result<Page, Error> {
        self.of_ntfy(account)?;
        let unread =
            || Error::of(Kind::Refused, self.vendor).answered(response.status, None, None, None);
        if !response.succeeded() {
            return Err(self.refusal(response).unwrap_or_else(unread));
        }
        let text = response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_TOPIC_BYTES)
            .and_then(|body| std::str::from_utf8(body).ok())
            .ok_or_else(unread)?;
        let limits = Limits::default()
            .bytes(MOST_TOPIC_BYTES)
            .depth(MOST_PAGE_DEPTH);
        let options = Options::new().limits(limits);
        let mut notices = Vec::new();
        // The sequences of notices that are deleted further on in the topic.
        let mut deleted: HashSet<String> = HashSet::new();
        for line in text.lines().rev() {
            if line.trim().is_empty() {
                continue;
            }
            let document = parse_unique(line, &options).map_err(|_| unread())?;
            let root = document.root();
            let event = text_at(&root, "event").ok_or_else(unread)?;
            let sequence = text_at(&root, "sequence_id").or_else(|| text_at(&root, "id"));
            match (event, sequence) {
                ("message", Some(sequence)) if !deleted.contains(sequence) => {
                    notices.extend(self.notice_found(&root));
                }
                ("message_delete", Some(sequence)) => {
                    deleted.insert(sequence.to_owned());
                }
                _ => {}
            }
        }
        let truncated = response
            .headers
            .get(TRUNCATED)
            .is_some_and(|said| said.expose().as_str() == "1");
        Ok(Page {
            truncated,
            ..Page::of(notices, None)
        })
    }

    /// The notice `message`, with the marker the link it opens carries.
    fn notice_found(&self, message: &Node<'_>) -> Option<Found> {
        let id = text_at(message, "id").filter(|id| shaped(Vendor::Ntfy, id))?;
        let (marker, route) =
            owned_mark(text_at(message, "click").and_then(|url| self.marked_link(url)));
        Some(Found {
            posted: Posted::found(Vendor::Ntfy, id.to_owned(), None),
            app: None,
            marker,
            route,
            linked: Vec::new(),
            pinned: None,
            replies_to: None,
            crossposted: None,
            system: false,
            thread: None,
        })
    }

    /// Holds `account` to one of ntfy's.
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where it is another vendor's.
    fn of_ntfy(&self, account: &Account) -> Result<(), Error> {
        if account.vendor == Vendor::Ntfy {
            Ok(())
        } else {
            Err(Error::of(Kind::BadId, self.vendor))
        }
    }
}

#[cfg(test)]
mod tests;
