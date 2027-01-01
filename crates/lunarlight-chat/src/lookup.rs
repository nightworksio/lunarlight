//! One message posted, looked up by its id: where it can be read, and
//! the message itself, read back as a page of history finds it.
//!
//! Slack answers a message posted with its timestamp alone, and a link to
//! the message is asked of it apart, so that an application that tells
//! someone where to read a post links to the message itself. An
//! application that kept a message's id and wants to know whether it is
//! still there, and what it carries, reads it back by that id, with no
//! page of history to search, and reads the replies posted in its thread,
//! which a Slack channel's history leaves out.

use lunarlight_http::status::NOT_FOUND;
use lunarlight_http::{Request, Response};
use lunarlight_json::Value;

use crate::act::{escaped, segment};
use crate::answer::{MOST_ANSWER_BYTES, Posted, member, object};
use crate::error::{Error, Kind};
use crate::history::{
    Account, Back, Cursor, Found, MOST_PAGE_BYTES, PAGE_MESSAGES, Page, at, list_at, notices,
    oldest, slack_next,
};
use crate::post::web;
use crate::request::room_url;
use crate::target::{Target, Way};
use crate::vendor::Vendor;

/// Discord's code of a message that is not there, `10008`, `Unknown
/// Message`
/// (<https://discord.com/developers/docs/topics/opcodes-and-status-codes#json-json-error-codes>).
const DISCORD_UNKNOWN_MESSAGE: &str = "10008";
/// Matrix's code of an event that is not there, or that the account may
/// not see
/// (<https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3roomsroomideventeventid>).
const MATRIX_NOT_FOUND: &str = "M_NOT_FOUND";

impl Target {
    /// The request for the link to `message`, which this target posted:
    /// Slack's `chat.getPermalink`, of the target's channel and the
    /// message's timestamp, and its workspace where the target is
    /// [`in_team`](Self::in_team)
    /// (<https://docs.slack.dev/reference/methods/chat.getPermalink/>).
    /// It reads at most [`MOST_ANSWER_BYTES`] of its answer.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but Slack's Web API, whose
    /// other vendors give a message's link where they give one, in their
    /// answer to it; [`Kind::BadId`] where `message` is another vendor's
    /// or has no id.
    pub fn permalink(&self, message: &Posted) -> Result<Request, Error> {
        self.tokened()?;
        let (Way::Api { base, place, .. }, Vendor::Slack) = (&self.way, self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let ts = self.aimed(message)?;
        let url = format!(
            "{base}/chat.getPermalink?channel={}&message_ts={}{}",
            escaped(place),
            escaped(ts),
            self.team_query('&'),
        );
        Ok(self.reading(url, MOST_ANSWER_BYTES))
    }

    /// What `response`, the answer to the request
    /// [`permalink`](Self::permalink) wrote, says: the link to the
    /// message.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read), such as [`Kind::Refused`] with Slack's
    /// `message_not_found` for a message that is not there; and
    /// [`Kind::BadId`] where the answer names no link that is a web
    /// address.
    pub fn read_permalink(&self, response: &Response) -> Result<String, Error> {
        let vendor = self.vendor;
        self.read(response)?;
        response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_ANSWER_BYTES)
            .and_then(object)
            .and_then(|read| {
                member(&read, "permalink").and_then(|link| link.as_str().map(ToOwned::to_owned))
            })
            .filter(|link| web(link))
            .ok_or_else(|| {
                Error::of(Kind::BadId, vendor).answered(response.status, None, None, None)
            })
    }

    /// The request for `message`, one this target posted, read back by its
    /// id, at most [`MOST_PAGE_BYTES`] of it: Slack's
    /// `conversations.history` of the target's channel up to and with the
    /// message's timestamp, one message long, with its metadata
    /// (<https://docs.slack.dev/reference/methods/conversations.history/>);
    /// Discord's message, in the thread the message is in where it is in
    /// one (<https://discord.com/developers/docs/resources/message#get-channel-message>);
    /// the Matrix room's event
    /// (<https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3roomsroomideventeventid>);
    /// the Mastodon status
    /// (<https://docs.joinmastodon.org/methods/statuses/#get>); the newest
    /// Gotify notice whose id is at most the message's, one notice long,
    /// with the client token the target is
    /// [`reading_with`](Self::reading_with), as Gotify gives no notice by
    /// its id (<https://gotify.net/api-docs>).
    ///
    /// A reply in a Slack thread is not in its channel's history, and is
    /// read among its thread's [`replies`](Self::replies).
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target reads no history, as
    /// [`history`](Self::history) says, and for an ntfy topic, whose
    /// history is read whole; [`Kind::BadId`] where `message` is
    /// another vendor's or has no id, or is a Gotify notice whose id no
    /// number is past.
    pub fn message(&self, message: &Posted) -> Result<Request, Error> {
        self.tokened()?;
        let Some(back) = self.back() else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        let id = self.aimed(message)?;
        let url = match back {
            Back::Slack { base, place } => format!(
                "{base}/conversations.history?channel={}&latest={}&inclusive=true&limit=1&include_all_metadata=true{}",
                escaped(place),
                escaped(id),
                self.team_query('&'),
            ),
            Back::Discord { base, place } => format!(
                "{base}/channels/{}/messages/{id}",
                message.thread().unwrap_or(place)
            ),
            Back::Matrix { base, place } => {
                format!(
                    "{}/event/{}",
                    room_url(base, place)?,
                    segment(self.vendor, id)?
                )
            }
            Back::Mastodon { base } => {
                format!("{base}/api/v1/statuses/{}", segment(self.vendor, id)?)
            }
            Back::Gotify { base } => {
                let since =
                    notices::since(id).ok_or_else(|| Error::of(Kind::BadId, self.vendor))?;
                format!("{base}/message?limit=1&since={since}")
            }
        };
        Ok(self.reading(url, MOST_PAGE_BYTES))
    }

    /// What `response`, the answer to the request
    /// [`message`](Self::message) wrote for `message`, says: the message,
    /// as a page of history finds it, where it is there and the account's
    /// own; nothing where it is gone, redacted, or another's.
    ///
    /// A message is gone where Discord answers `404` with `10008`,
    /// `Unknown Message`
    /// (<https://discord.com/developers/docs/topics/opcodes-and-status-codes#json-json-error-codes>),
    /// Matrix `404` with `M_NOT_FOUND`, Mastodon `404`, and where Slack's
    /// history holds no message of its timestamp, or Gotify's none of its
    /// id.
    ///
    /// # Errors
    ///
    /// As [`read_history`](Self::read_history); and [`Kind::BadId`] where
    /// `message` is another vendor's or has no id.
    pub fn read_message(
        &self,
        account: &Account,
        message: &Posted,
        response: &Response,
    ) -> Result<Option<Found>, Error> {
        let back = self.reading_back(account)?;
        let id = self.aimed(message)?;
        if !response.succeeded()
            && self
                .refusal(response)
                .is_some_and(|refused| self.gone(&refused))
        {
            return Ok(None);
        }
        self.listing(response, |root| {
            let found = match self.vendor {
                Vendor::Slack | Vendor::Gotify => list_at(root, "messages")?
                    .next()
                    .and_then(|first| self.found(back, account, &first)),
                _ if matches!(root.value(), Value::Object(_)) => self.found(back, account, root),
                _ => return None,
            };
            Some(found.filter(|found| found.posted().id() == Some(id)))
        })
    }

    /// The request for a page of the replies in the thread of `message`,
    /// one `account` posted, oldest first: the first page, or the one
    /// `cursor` names. Each reads at most [`MOST_PAGE_BYTES`].
    ///
    /// Slack's `conversations.replies` of the message's timestamp, with
    /// each reply's metadata
    /// (<https://docs.slack.dev/reference/methods/conversations.replies/>);
    /// Discord's messages of the thread opened from the message, whose id
    /// is the message's, a forum post's among them
    /// (<https://discord.com/developers/docs/resources/channel#start-thread-from-message>),
    /// newest first, before the oldest of the page before.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that reads no history, as
    /// [`history`](Self::history) says, for Matrix and Mastodon, whose
    /// replies it finds with the rest, and for Gotify, which threads none;
    /// [`Kind::BadId`] where `account` or `message` is another vendor's,
    /// or `message` has no id.
    pub fn replies(
        &self,
        account: &Account,
        message: &Posted,
        cursor: Option<&Cursor>,
    ) -> Result<Request, Error> {
        self.reading_back(account)?;
        let id = self.aimed(message)?;
        let after = |name: &str| {
            cursor
                .map(|cursor| format!("&{name}={}", escaped(cursor.as_str())))
                .unwrap_or_default()
        };
        let url = match (&self.way, self.vendor) {
            (Way::Api { base, place, .. }, Vendor::Slack) => format!(
                "{base}/conversations.replies?channel={}&ts={}&limit={PAGE_MESSAGES}&include_all_metadata=true{}{}",
                escaped(place),
                escaped(id),
                after("cursor"),
                self.team_query('&'),
            ),
            (Way::Api { base, .. }, Vendor::Discord) => format!(
                "{base}/channels/{id}/messages?limit={PAGE_MESSAGES}{}",
                after("before")
            ),
            _ => return Err(Error::of(Kind::Unsupported, self.vendor)),
        };
        Ok(self.reading(url, MOST_PAGE_BYTES))
    }

    /// What `response`, the answer to the request
    /// [`replies`](Self::replies) wrote for `message`, holds: the replies
    /// `account` posted in the message's thread, each replying to it, and
    /// where the next page begins. The message itself is left out.
    ///
    /// Slack names the next page by its cursor; Discord's begins before
    /// the oldest message of a page that is full.
    ///
    /// # Errors
    ///
    /// As [`read_history`](Self::read_history), and as
    /// [`replies`](Self::replies).
    pub fn read_replies(
        &self,
        account: &Account,
        message: &Posted,
        response: &Response,
    ) -> Result<Page, Error> {
        let back = self.reading_back(account)?;
        let root = self.aimed(message)?;
        let replying =
            |found: Found| (found.posted().id() != Some(root)).then(|| found.replying_to(root));
        match self.vendor {
            Vendor::Slack => self.listing(response, |page| {
                let found = self
                    .listed(back, account, at(page, "messages")?)?
                    .into_iter()
                    .filter_map(replying)
                    .collect();
                Some(Page::of(found, slack_next(page)))
            }),
            Vendor::Discord => self.listing(response, |page| {
                let found = self
                    .listed(back, account, *page)?
                    .into_iter()
                    .filter_map(replying)
                    .collect();
                Some(Page::of(found, oldest(page, PAGE_MESSAGES, self.vendor)))
            }),
            _ => Err(Error::of(Kind::Unsupported, self.vendor)),
        }
    }

    /// Whether `refused` says the message asked for is not there, as the
    /// target's vendor says it.
    fn gone(&self, refused: &Error) -> bool {
        refused.status() == Some(NOT_FOUND)
            && match self.vendor {
                Vendor::Discord => refused.code() == Some(DISCORD_UNKNOWN_MESSAGE),
                Vendor::Matrix => refused.code() == Some(MATRIX_NOT_FOUND),
                Vendor::Mastodon => true,
                Vendor::Slack
                | Vendor::Teams
                | Vendor::Ntfy
                | Vendor::Gotify
                | Vendor::Apprise
                | Vendor::Webhook => false,
            }
    }
}

#[cfg(test)]
mod tests;
