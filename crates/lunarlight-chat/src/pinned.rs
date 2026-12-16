//! The messages pinned in a channel, and the posts pinned in a Discord
//! forum, read page by page.
//!
//! An application that pins its newest post unpins the one it pinned
//! before, and finds it where the vendor lists what is pinned: a channel's
//! pins list its pinned messages, newest first, and a forum's pinned posts
//! are its threads Discord marks as pinned, read from its server's active
//! threads.

use lunarlight_http::{Request, Response};
use lunarlight_json::{Node, Value};

use crate::act::segment;
use crate::error::{Error, Kind};
use crate::history::{Account, Cursor, Found, MOST_PAGE_BYTES, Page, at, text_at};
use crate::target::{Target, Way, snowflake};
use crate::vendor::Vendor;

/// How many pins a page of a Discord channel's asks for: the most it
/// gives (<https://discord.com/developers/docs/resources/message#get-channel-pins>).
pub const PAGE_PINS: usize = 50;

impl Target {
    /// The request for a page of the messages pinned in the target's
    /// channel, newest pin first: the first page, or the one `cursor`
    /// names. It reads at most [`MOST_PAGE_BYTES`].
    ///
    /// Discord's channel pins, [`PAGE_PINS`] at a time, before the time
    /// the last of the page before was pinned
    /// (<https://discord.com/developers/docs/resources/message#get-channel-pins>);
    /// Slack's `pins.list` of the channel, which lists every pin at once
    /// (<https://docs.slack.dev/reference/methods/pins.list/>). A Matrix
    /// room keeps its pins as one event, which [`pins`](Self::pins) reads.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but Slack's Web API and a
    /// Discord bot, and for a Slack `cursor`, as Slack's list has no
    /// later page.
    pub fn pinned_messages(&self, cursor: Option<&Cursor>) -> Result<Request, Error> {
        let url = match (&self.way, self.vendor, cursor) {
            (Way::Api { base, place, .. }, Vendor::Slack, None) => format!(
                "{base}/pins.list?channel={}{}",
                segment(place),
                self.team_query('&'),
            ),
            (Way::Api { base, place, .. }, Vendor::Discord, _) => format!(
                "{base}/channels/{place}/messages/pins?limit={PAGE_PINS}{}",
                cursor
                    .map(|cursor| format!("&before={}", segment(cursor.as_str())))
                    .unwrap_or_default()
            ),
            _ => return Err(Error::of(Kind::Unsupported, self.vendor)),
        };
        Ok(self.reading(url, MOST_PAGE_BYTES))
    }

    /// What `response`, the answer to the request
    /// [`pinned_messages`](Self::pinned_messages) wrote, holds: the pinned messages of
    /// `account`, newest pin first, each read as a page of history reads
    /// it and pinned, and where the next page begins.
    ///
    /// Discord's next page begins before the time the last pin of a page
    /// was pinned, where it says it has more; Slack's list is whole, and
    /// only its messages pinned in the target's channel are read of it.
    ///
    /// # Errors
    ///
    /// As [`read_history`](Self::read_history); and
    /// [`Kind::Unsupported`] as [`pinned_messages`](Self::pinned_messages).
    pub fn read_pinned_messages(
        &self,
        account: &Account,
        response: &Response,
    ) -> Result<Page, Error> {
        let back = self.reading_back(account)?;
        let pinned =
            |message: Node<'_>| self.found(back, account, &message).map(Found::pinned_here);
        match (&self.way, self.vendor) {
            (Way::Api { place, .. }, Vendor::Slack) => self.listing(response, |root| {
                let found = at(root, "items")?
                    .children()
                    .filter(|item| text_at(item, "type") == Some("message"))
                    .filter(|item| {
                        text_at(item, "channel").is_none_or(|channel| channel == place.as_str())
                    })
                    .filter_map(|item| at(&item, "message"))
                    .filter_map(pinned)
                    .collect();
                Some(Page::of(found, None))
            }),
            (Way::Api { .. }, Vendor::Discord) => self.listing(response, |root| {
                let items = at(root, "items")?;
                let found = items
                    .children()
                    .filter_map(|item| at(&item, "message"))
                    .filter_map(pinned)
                    .collect();
                let more = matches!(
                    at(root, "has_more").map(|more| more.value()),
                    Some(Value::Bool(true))
                );
                let next = items
                    .children()
                    .last()
                    .and_then(|item| text_at(&item, "pinned_at"))
                    .filter(|_| more)
                    .map(Cursor::new);
                Some(Page::of(found, next))
            }),
            _ => Err(Error::of(Kind::Unsupported, self.vendor)),
        }
    }

    /// The request for the threads active in the Discord server `guild`,
    /// among them the target's forum's posts, at most [`MOST_PAGE_BYTES`]
    /// of them (<https://discord.com/developers/docs/resources/guild#list-active-guild-threads>):
    /// a forum lists no pins of its own, and a post pinned in it is a
    /// thread Discord marks as pinned
    /// (<https://discord.com/developers/docs/resources/channel#channel-object-channel-flags>).
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for any target but a Discord bot;
    /// [`Kind::BadId`] where `guild` is not written as Discord writes
    /// an id.
    pub fn pinned_posts(&self, guild: &str) -> Result<Request, Error> {
        let (Way::Api { base, .. }, Vendor::Discord) = (&self.way, self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        if !snowflake(guild) {
            return Err(Error::of(Kind::BadId, self.vendor));
        }
        Ok(self.reading(
            format!("{base}/guilds/{guild}/threads/active"),
            MOST_PAGE_BYTES,
        ))
    }

    /// What `response`, the answer to the request
    /// [`pinned_posts`](Self::pinned_posts) wrote, holds: the posts of the
    /// target's forum that `account` opened and Discord marks as pinned,
    /// each a message in its own thread, whose id is the thread's, with
    /// the thread as it is described. Its marker is not in the list, and
    /// [`read_message`](Self::read_message) reads it.
    ///
    /// # Errors
    ///
    /// As [`read_history`](Self::read_history); and
    /// [`Kind::Unsupported`] as [`pinned_posts`](Self::pinned_posts).
    pub fn read_pinned_posts(
        &self,
        account: &Account,
        response: &Response,
    ) -> Result<Vec<Found>, Error> {
        self.reading_back(account)?;
        let (Way::Api { place, .. }, Vendor::Discord) = (&self.way, self.vendor) else {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        };
        self.listing(response, |root| {
            Some(
                at(root, "threads")?
                    .children()
                    .filter(|thread| text_at(thread, "parent_id") == Some(place.as_str()))
                    .filter(|thread| text_at(thread, "owner_id") == Some(account.id()))
                    .filter_map(|thread| Found::pinned_post(&thread))
                    .collect(),
            )
        })
    }
}

#[cfg(test)]
mod tests;
