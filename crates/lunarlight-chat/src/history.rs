//! A channel's history read back, to find the posts a target marked.
//!
//! An application that lost what it kept of its posts, or never kept it,
//! finds them again where it posted them: each post carries a marker of
//! the application's choosing, and the channel's messages are read back,
//! page by page and newest first, for the account's own that carry one.
//! A post's marker is written where the vendor keeps it and gives it back
//! as it was written: in a Slack message's metadata, in a Matrix event's
//! content, in a Gotify notice's extras, and as the fragment of the link of
//! a Discord bot's, a Mastodon or an ntfy post, which shows it to whoever
//! follows the link and changes nothing of where it leads. A post's route,
//! where it carries one, is written beside its marker and read back with it,
//! so that one thing told along several routes to one channel is found once
//! for each.

use jiff::Timestamp;
use lunarlight_http::{Method, Request, Response};
use lunarlight_json::{Limits, Node, Options, Value, parse_unique};
use lunarlight_secret::SecretText;

use crate::act::segment;
use crate::answer::{MOST_ANSWER_BYTES, MOST_ID_BYTES, Posted, matrix_to, member, object, shaped};
use crate::app::app_id;
use crate::error::{Error, Kind};
pub(crate) use crate::members::{at, items, list_at, number, optional_list_at, text_at};
use crate::post::web;
use crate::request::{GOTIFY_KEY, MATRIX_MESSAGE, room_url};
use crate::target::{Target, Way};
use crate::vendor::Vendor;
use crate::write::{MATRIX_REPLACE, MATRIX_THREAD};

/// The name a target marks each post under where it is given none. An
/// application gives one of its own, so that it finds its posts and no
/// other's.
pub const MARKING: &str = "lunarlight";
/// The most bytes of a post's marker.
pub const MOST_MARKER_BYTES: usize = 64;
/// The most bytes of the name a target marks posts under.
pub const MOST_MARKING_BYTES: usize = 64;
/// The most bytes of a page of history that is read: a hundred messages,
/// each with its blocks, its embeds or its HTML, are rarely a megabyte, and
/// a longer page is refused rather than read in part.
pub const MOST_PAGE_BYTES: usize = 4 * 1024 * 1024;
/// How many messages a page of Slack's or Discord's history asks for: the
/// most Discord gives
/// (<https://discord.com/developers/docs/resources/message#get-channel-messages>),
/// and the number Slack advises
/// (<https://docs.slack.dev/reference/methods/conversations.history/>).
pub const PAGE_MESSAGES: usize = 100;
/// How many events a page of a Matrix room's history asks for: as many as
/// [`MOST_PAGE_BYTES`] hold at their longest, so that no page a room
/// gives is longer than is read, which asking again would not shorten.
///
/// An event is at most 65,536 bytes
/// (<https://spec.matrix.org/latest/client-server-api/#size-limits>), and
/// a homeserver writes up to three more beside it: its newest edit, and
/// the latest event of the thread it opened with that one's newest edit
/// (<https://spec.matrix.org/latest/client-server-api/#aggregations-of-child-events>).
/// Fifteen events so written are 3,932,160 bytes, and the 262,144 left
/// are for the page's tokens and what a homeserver says of each event.
pub const PAGE_EVENTS: usize = 15;
/// How many statuses a page of a Mastodon account's asks for: the most it
/// gives (<https://docs.joinmastodon.org/methods/accounts/#statuses>).
pub const PAGE_STATUSES: usize = 40;

/// The flag of a Discord message published to the channels that follow
/// its own, `CROSSPOSTED`
/// (<https://discord.com/developers/docs/resources/message#message-object-message-flags>).
const DISCORD_CROSSPOSTED: u64 = 1;
/// The flag of a Discord thread pinned to the top of its forum, `PINNED`
/// (<https://discord.com/developers/docs/resources/channel#channel-object-channel-flags>).
const DISCORD_PINNED: u64 = 2;
/// The types of a Discord message someone wrote, `DEFAULT` and `REPLY`;
/// every other type is one Discord writes of what was done, such as a
/// pin or a thread opened
/// (<https://discord.com/developers/docs/resources/message#message-object-message-types>).
const DISCORD_WRITTEN: [u64; 2] = [0, 19];
/// The subtypes of a Slack message an app wrote, `bot_message` and
/// `thread_broadcast`, a reply sent to its channel too; every other
/// subtype is one Slack writes of what was done, such as a pin or a
/// member who joined (<https://docs.slack.dev/reference/events/message/>).
const SLACK_WRITTEN: [&str; 2] = ["bot_message", "thread_broadcast"];

/// How deep a page is read: a Slack message's blocks nest their elements,
/// and no member read is deeper than five objects below the top.
const MOST_PAGE_DEPTH: usize = 64;

/// Whether `marker` is written as a post's marker is: lower-case ASCII
/// letters, digits, `-` and `_`, which a link's fragment, a Matrix event's
/// content and Slack's metadata each hold as they are written.
pub(crate) fn marker_value(marker: &str) -> bool {
    (1..=MOST_MARKER_BYTES).contains(&marker.len())
        && marker.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
}

/// Whether `name` is written as the name posts are marked under is:
/// lower-case ASCII letters, digits, `_` and `.`, beginning with a letter
/// and ending with a letter or a digit. It holds no `-`, so a link's
/// fragment, the name, `-` and the marker, is read back one way alone.
pub(crate) fn marking_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    (1..=MOST_MARKING_BYTES).contains(&bytes.len())
        && bytes.first().is_some_and(u8::is_ascii_lowercase)
        && bytes
            .last()
            .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit())
        && bytes.iter().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || *byte == b'_' || *byte == b'.'
        })
}

/// The account a target posts as, whose messages its history is searched
/// for: a Slack bot's `bot_id`, a Discord bot's user id, a Matrix user id,
/// a Mastodon account's id, a Gotify application's. A Slack token that is
/// no bot's has none, and its scopes are named all the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    vendor: Vendor,
    id: Option<String>,
    /// The Slack app its bot belongs to.
    pub(crate) app: Option<String>,
    pub(crate) scopes: Option<Vec<String>>,
    pub(crate) enterprise_install: Option<bool>,
    /// Whether a Mastodon account approves each follower.
    pub(crate) locked: Option<bool>,
}

impl Account {
    /// The account of `vendor` whose id is `id`, as an earlier answer gave
    /// it and the caller kept it.
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where `id` is empty, longer than
    /// [`MOST_ID_BYTES`], or holds a byte that is not
    /// printable ASCII.
    pub fn kept(vendor: Vendor, id: &str) -> Result<Self, Error> {
        let named = !id.is_empty()
            && id.len() <= MOST_ID_BYTES
            && id.bytes().all(|byte| byte.is_ascii_graphic());
        if !named {
            return Err(Error::of(Kind::BadId, vendor));
        }
        Ok(Self {
            id: Some(id.to_owned()),
            ..Self::unnamed(vendor)
        })
    }

    /// An account of `vendor` that names no id.
    const fn unnamed(vendor: Vendor) -> Self {
        Self {
            vendor,
            id: None,
            app: None,
            scopes: None,
            enterprise_install: None,
            locked: None,
        }
    }

    /// The vendor it is an account of.
    #[must_use]
    pub const fn vendor(&self) -> Vendor {
        self.vendor
    }

    /// Its id; nothing for a Slack token that is no bot's, whose messages
    /// are not told from another's.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// Whether it is the account `named` names: an account of no id is
    /// none, and so is one a message names none of.
    pub(crate) fn is(&self, named: Option<&str>) -> bool {
        named.is_some_and(|named| self.id() == Some(named))
    }
}

/// Where the next page of a history begins, as the vendor named it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor(String);

impl Cursor {
    /// The cursor `text`, as a page named it and the caller kept it.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self(text.to_owned())
    }

    /// The cursor, as the vendor wrote it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One of the account's own messages, found in a page of history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    posted: Posted,
    /// The Slack app or the Gotify application that posted it.
    pub(crate) app: Option<String>,
    marker: Option<String>,
    route: Option<String>,
    pinned: Option<bool>,
    replies_to: Option<String>,
    crossposted: Option<bool>,
    system: bool,
    thread: Option<FoundThread>,
}

impl Found {
    /// The message, as an answer to its post names it.
    #[must_use]
    pub const fn posted(&self) -> &Posted {
        &self.posted
    }

    /// The marker it carries under the target's name, where it carries
    /// one.
    #[must_use]
    pub fn marker(&self) -> Option<&str> {
        self.marker.as_deref()
    }

    /// The route it carries beside its marker, where it carries one: the
    /// `route` of a Slack message's metadata and of a Gotify notice's
    /// extras, the member the target's name
    /// and `.route` name in a Matrix event's content, and the part of a
    /// link's fragment between the name and the marker,
    /// `{marking}-{route}.{marker}`. A route is read only where a marker
    /// is, as it is written only beside one.
    #[must_use]
    pub fn route(&self) -> Option<&str> {
        self.route.as_deref()
    }

    /// Whether it is pinned, where the vendor says: Slack, Discord and
    /// Mastodon do, and a Matrix room keeps its pins apart.
    #[must_use]
    pub const fn pinned(&self) -> Option<bool> {
        self.pinned
    }

    /// The id of the message it replies to in a thread, where it is a
    /// reply: the first of its Slack or Matrix thread, the Mastodon status
    /// it replies to.
    #[must_use]
    pub fn replies_to(&self) -> Option<&str> {
        self.replies_to.as_deref()
    }

    /// Whether it was published to the channels that follow its own,
    /// where the vendor says: a Discord message in an announcement
    /// channel.
    #[must_use]
    pub const fn crossposted(&self) -> Option<bool> {
        self.crossposted
    }

    /// Whether it is one the vendor wrote of what the account did, and
    /// not one the account wrote: a Discord message of a type other than
    /// a message or a reply, such as the one that says a message was
    /// pinned or a thread opened, or a Slack message of a subtype other
    /// than an app's message or its reply sent to the channel too.
    #[must_use]
    pub const fn system(&self) -> bool {
        self.system
    }

    /// The thread opened from it, where one was: a Discord thread, whose
    /// id is the message's.
    #[must_use]
    pub const fn thread(&self) -> Option<&FoundThread> {
        self.thread.as_ref()
    }

    /// The same, pinned: as a list of pins finds it.
    pub(crate) fn pinned_here(self) -> Self {
        Self {
            pinned: Some(true),
            ..self
        }
    }

    /// The post of a Discord forum that opened the thread `thread`, a
    /// channel, where Discord marks the thread as pinned in its forum: the
    /// post's first message, whose id is the thread's, in that thread.
    pub(crate) fn pinned_post(thread: &Node<'_>) -> Option<Self> {
        if number(thread, "flags").is_none_or(|flags| flags & DISCORD_PINNED == 0) {
            return None;
        }
        let opened = found_thread(thread, None)?;
        let posted = Posted::kept_in_thread(Vendor::Discord, opened.id(), opened.id()).ok()?;
        Some(Self {
            posted,
            app: None,
            marker: None,
            route: None,
            pinned: Some(true),
            replies_to: None,
            crossposted: None,
            system: false,
            thread: Some(opened),
        })
    }

    /// The same, a reply in the thread of the message `root`.
    pub(crate) fn replying_to(self, root: &str) -> Self {
        Self {
            replies_to: Some(root.to_owned()),
            ..self
        }
    }
}

/// A thread opened from a message found, as the vendor describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FoundThread {
    id: String,
    opened: Option<Timestamp>,
    archived: bool,
    locked: bool,
}

impl FoundThread {
    /// The thread's id: a Discord channel's.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// When it was opened, where the vendor says: Discord's
    /// `create_timestamp`, which a thread opened before 2022 does not
    /// have, and else the time of the message it was opened from, where
    /// that is given, as the earliest it can have been opened
    /// (<https://discord.com/developers/docs/resources/channel#thread-metadata-object>).
    #[must_use]
    pub const fn opened(&self) -> Option<Timestamp> {
        self.opened
    }

    /// Whether it is archived: out of the channel's list until someone
    /// writes in it.
    #[must_use]
    pub const fn archived(&self) -> bool {
        self.archived
    }

    /// Whether it is locked: only who may manage threads opens it again.
    #[must_use]
    pub const fn locked(&self) -> bool {
        self.locked
    }
}

/// A page of history: the account's own messages on it, newest first, and
/// where the next page begins, where there is one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Page {
    found: Vec<Found>,
    next: Option<Cursor>,
    truncated: bool,
}

impl Page {
    /// The account's own messages on it, newest first.
    #[must_use]
    pub fn found(&self) -> &[Found] {
        &self.found
    }

    /// The first of them that carries `marker`.
    #[must_use]
    pub fn marked(&self, marker: &str) -> Option<&Found> {
        self.found
            .iter()
            .find(|found| found.marker.as_deref() == Some(marker))
    }

    /// Where the next page begins, where there is one.
    #[must_use]
    pub const fn next(&self) -> Option<&Cursor> {
        self.next.as_ref()
    }

    /// The page of `found`, whose next begins where `next` says.
    pub(crate) const fn of(found: Vec<Found>, next: Option<Cursor>) -> Self {
        Self {
            found,
            next,
            truncated: false,
        }
    }
}

impl Target {
    /// The request that asks who the target posts as: Slack's `auth.test`,
    /// Discord's `/users/@me`, Matrix's `/account/whoami`, Mastodon's
    /// `verify_credentials`.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the target names nobody it posts as: a
    /// webhook, a Teams bot, Apprise, and ntfy and Gotify, whose history
    /// needs no name ([`Account::of_topic`], [`Account::of_server`]).
    pub fn whoami(&self) -> Result<Request, Error> {
        self.tokened()?;
        let url = match (&self.way, self.vendor) {
            (Way::Api { base, .. } | Way::Unplaced { base, .. }, Vendor::Slack) => {
                format!("{base}/auth.test{}", self.team_query('?'))
            }
            (Way::Api { base, .. } | Way::Unplaced { base, .. }, Vendor::Discord) => {
                format!("{base}/users/@me")
            }
            (Way::Api { base, .. } | Way::Unplaced { base, .. }, Vendor::Matrix) => {
                format!("{base}/_matrix/client/v3/account/whoami")
            }
            (Way::Server { base, .. }, Vendor::Mastodon) => {
                format!("{base}/api/v1/accounts/verify_credentials")
            }
            _ => return Err(Error::of(Kind::Unsupported, self.vendor)),
        };
        Ok(self.reading(url, MOST_ANSWER_BYTES))
    }

    /// What `response`, the answer to the request
    /// [`whoami`](Self::whoami) wrote, says the target posts as.
    ///
    /// A Slack account names the scopes its token was granted and whether
    /// its app is installed across an Enterprise Grid organization. A
    /// Slack token that is no bot's names no `bot_id`: its account has no
    /// id, and names its scopes all the same, so that what a token lacks
    /// is told of any token. A Mastodon account says whether it is
    /// [`locked`](Account::locked).
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read), and [`Kind::BadId`] where the answer is
    /// not read, names an id not written as one is, or names no account
    /// on any vendor but Slack.
    pub fn read_whoami(&self, response: &Response) -> Result<Account, Error> {
        let vendor = self.vendor;
        self.read(response)?;
        let name = match vendor {
            Vendor::Slack => "bot_id",
            Vendor::Matrix => "user_id",
            _ => "id",
        };
        let nameless =
            || Error::of(Kind::BadId, vendor).answered(response.status, None, None, None);
        let read = response
            .body
            .as_deref()
            .and_then(object)
            .ok_or_else(nameless)?;
        let id = member(&read, name).and_then(|id| id.as_str());
        if vendor != Vendor::Slack {
            let locked = flag(&read.root(), "locked").filter(|_| vendor == Vendor::Mastodon);
            let account = Account::kept(vendor, id.ok_or_else(nameless)?)?;
            return Ok(Account { locked, ..account });
        }
        let account = match id {
            Some(id) => Account::kept(vendor, id)?,
            None => Account::unnamed(vendor),
        };
        Ok(Account {
            scopes: crate::conversation::granted(response),
            enterprise_install: flag(&read.root(), "is_enterprise_install"),
            ..account
        })
    }

    /// The request for a page of the channel's history, newest first:
    /// the first page, or the one `cursor` names.
    ///
    /// Slack's `conversations.history`, with each message's metadata;
    /// Discord's channel messages, before the oldest of the page before;
    /// Matrix's room messages, [`PAGE_EVENTS`] at a time, backwards from
    /// the token of the page before; the Mastodon account's own statuses,
    /// none of them a boost. Each reads at most [`MOST_PAGE_BYTES`]. An
    /// ntfy topic's notices are asked for [whole](Account::of_topic).
    ///
    /// A Gotify server's are asked for [`PAGE_NOTICES`] at a time, before
    /// the oldest of the page before, with the client token it is
    /// [`reading_with`](Self::reading_with): those of
    /// [every application](Account::of_server), or of the one whose id the
    /// account is kept under.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a webhook, a Teams bot, Apprise, and a
    /// Gotify server that is not [`reading_with`](Self::reading_with) a
    /// client token; [`Kind::BadId`] where `account` is another vendor's or has no id, as none of its
    /// messages could be found, an ntfy topic's and a Gotify server's alone
    /// naming none, or names a Gotify application by no number.
    pub fn history(&self, account: &Account, cursor: Option<&Cursor>) -> Result<Request, Error> {
        if let Some((base, topic)) = self.topic() {
            return self.topic_history(account, base, topic, cursor);
        }
        let back = self.reading_back(account)?;
        let after = |name: &str| {
            cursor
                .map(|cursor| format!("&{name}={}", segment(cursor.as_str())))
                .unwrap_or_default()
        };
        let url = match back {
            Back::Slack { base, place } => format!(
                "{base}/conversations.history?channel={}&limit={PAGE_MESSAGES}&include_all_metadata=true{}{}",
                segment(place),
                after("cursor"),
                self.team_query('&'),
            ),
            Back::Discord { base, place } => format!(
                "{base}/channels/{place}/messages?limit={PAGE_MESSAGES}{}",
                after("before")
            ),
            Back::Matrix { base, place } => format!(
                "{}/messages?dir=b&limit={PAGE_EVENTS}{}",
                room_url(base, place),
                after("from")
            ),
            Back::Mastodon { base } => format!(
                "{base}/api/v1/accounts/{}/statuses?limit={PAGE_STATUSES}&exclude_reblogs=true{}",
                segment(self.owner(account)?),
                after("max_id")
            ),
            Back::Gotify { base } => format!(
                "{base}{}/message?limit={PAGE_NOTICES}{}",
                notices::path(account),
                after("since")
            ),
        };
        Ok(self.reading(url, MOST_PAGE_BYTES))
    }

    /// What `response`, the answer to the request
    /// [`history`](Self::history) wrote, holds: the messages of `account`
    /// on the page, each with the marker it carries under the target's
    /// name, and where the next page begins.
    ///
    /// Slack names the next page by its cursor, where there is one, and
    /// Matrix by its token for as long as the room may hold more, however
    /// few events the page holds; Discord's and Mastodon's next page
    /// begins before the oldest message of a page that is full, and
    /// Gotify's before the notice its page says it ends at. A Matrix
    /// edit or a redacted event is no message of its own.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) for a refusal; [`Kind::Refused`] with the
    /// status for a page that is not read: longer than
    /// [`MOST_PAGE_BYTES`], not JSON, with a member named twice, or whose
    /// messages are written as no list, which are never read as none, or a
    /// Gotify page that does not say where it ends;
    /// [`Kind::BadId`] and [`Kind::Unsupported`] as
    /// [`history`](Self::history).
    pub fn read_history(&self, account: &Account, response: &Response) -> Result<Page, Error> {
        if self.topic().is_some() {
            return self.read_topic(account, response);
        }
        let back = self.reading_back(account)?;
        self.listing(response, |root| match self.vendor {
            Vendor::Slack => {
                let found = self.listed(back, account, at(root, "messages")?)?;
                Some(Page::of(found, slack_next(root)))
            }
            Vendor::Matrix => {
                let found = self.listed(back, account, at(root, "chunk")?)?;
                Some(Page::of(found, matrix_next(root)))
            }
            Vendor::Gotify => {
                let found = self.listed(back, account, at(root, "messages")?)?;
                Some(Page::of(found, notices::next(&at(root, "paging")?)))
            }
            _ => {
                let full = if self.vendor == Vendor::Mastodon {
                    PAGE_STATUSES
                } else {
                    PAGE_MESSAGES
                };
                let found = self.listed(back, account, *root)?;
                Some(Page::of(found, oldest(root, full, self.vendor)))
            }
        })
    }

    /// Whether the target reads its messages back, for `account`: Slack's
    /// Web API, a Discord bot, a Matrix room, a Mastodon account and a
    /// Gotify server with a client token do.
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where `account` is another vendor's or has no id,
    /// but a Gotify server's;
    /// [`Kind::Unsupported`] where the target reads nothing back.
    pub(crate) fn reading_back(&self, account: &Account) -> Result<Back<'_>, Error> {
        self.tokened()?;
        if self.vendor == Vendor::Gotify {
            self.of_gotify(account)?;
        } else {
            self.owner(account)?;
        }
        self.back()
            .ok_or_else(|| Error::of(Kind::Unsupported, self.vendor))
    }

    /// The id of `account`, where it is this target's vendor's and has one.
    pub(crate) fn owner<'a>(&self, account: &'a Account) -> Result<&'a str, Error> {
        account
            .id()
            .filter(|_| account.vendor == self.vendor)
            .ok_or_else(|| Error::of(Kind::BadId, self.vendor))
    }

    /// Where the target reads its messages back from, where it does:
    /// Slack's Web API, a Discord bot, a Matrix room, a Mastodon account
    /// and a Gotify server with a client token do.
    pub(crate) fn back(&self) -> Option<Back<'_>> {
        Some(match (&self.way, self.vendor) {
            (Way::Api { base, place, .. }, Vendor::Slack) => Back::Slack { base, place },
            (Way::Api { base, place, .. }, Vendor::Discord) => Back::Discord { base, place },
            (Way::Api { base, place, .. }, Vendor::Matrix) => Back::Matrix { base, place },
            (Way::Server { base, .. }, Vendor::Mastodon) => Back::Mastodon { base },
            (Way::Server { base, .. }, Vendor::Gotify) if self.reader.is_some() => {
                Back::Gotify { base }
            }
            _ => return None,
        })
    }

    /// What `response`, an answer this target asked to read back, holds,
    /// as `read` reads it from its JSON.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read) for a refusal, Slack's `"ok": false` among
    /// them; [`Kind::Refused`] with the status for an answer that is not
    /// read: longer than [`MOST_PAGE_BYTES`], not JSON, with a member
    /// named twice, or one `read` reads nothing of.
    pub(crate) fn listing<T>(
        &self,
        response: &Response,
        read: impl FnOnce(&Node<'_>) -> Option<T>,
    ) -> Result<T, Error> {
        let vendor = self.vendor;
        let unread =
            || Error::of(Kind::Refused, vendor).answered(response.status, None, None, None);
        if !response.succeeded() {
            return Err(self.refusal(response).unwrap_or_else(unread));
        }
        let text = response
            .body
            .as_deref()
            .filter(|body| body.len() <= MOST_PAGE_BYTES)
            .and_then(|body| std::str::from_utf8(body).ok())
            .ok_or_else(unread)?;
        // A member named twice is read as the first by some readers and the
        // last by others, so such an answer is not read.
        let document = parse_unique(
            text,
            &Options::new().limits(
                Limits::default()
                    .bytes(MOST_PAGE_BYTES)
                    .depth(MOST_PAGE_DEPTH),
            ),
        )
        .map_err(|_| unread())?;
        let root = document.root();
        if vendor == Vendor::Slack
            && !matches!(
                at(&root, "ok").map(|ok| ok.value()),
                Some(Value::Bool(true))
            )
        {
            return Err(self.refusal(response).unwrap_or_else(unread));
        }
        read(&root).ok_or_else(unread)
    }

    /// The refusal `response` is, as [`read`](Self::read) reads it.
    pub(crate) fn refusal(&self, response: &Response) -> Option<Error> {
        self.read(response).err()
    }

    /// A `GET` of `url` with the target's agent and its credential, a
    /// Gotify server's client token where it has one, reading at most
    /// `most` bytes of its answer.
    pub(crate) fn reading(&self, url: String, most: usize) -> Request {
        let asked = Request::new(Method::Get, SecretText::plain(url));
        let request = match &self.reader {
            Some(reader) => asked.header(GOTIFY_KEY, reader.value()),
            None => self.authorized(asked),
        };
        self.identify(request).at_most(most)
    }

    /// The marker the link `url` carries as its fragment under the
    /// target's name, and the route beside it where there is one: the
    /// fragment is the name, `-`, and the marker, or the route, `.` and
    /// the marker. Neither a marker nor a route holds a `.`, and the name
    /// holds no `-`, so the fragment is read one way alone.
    fn marked_link<'u>(&self, url: &'u str) -> Option<(&'u str, Option<&'u str>)> {
        let (_, fragment) = url.split_once('#')?;
        let mark = fragment
            .strip_prefix(self.marking.as_str())?
            .strip_prefix('-')?;
        let (route, marker) = mark
            .split_once('.')
            .map_or((None, mark), |(route, marker)| (Some(route), marker));
        let read = marker_value(marker) && route.is_none_or(marker_value);
        read.then_some((marker, route))
    }

    /// The messages of the list `list` that `account` posted, read back
    /// from `back`, in its order, each read as [`found`](Self::found)
    /// reads one. Nothing where `list` is no list, as [`items`] says.
    pub(crate) fn listed(
        &self,
        back: Back<'_>,
        account: &Account,
        list: Node<'_>,
    ) -> Option<Vec<Found>> {
        Some(
            items(&list)?
                .filter_map(|message| self.found(back, account, &message))
                .collect(),
        )
    }

    /// The message `message`, read back from `back` as its vendor writes
    /// one, where `account` posted it: a Slack message, a Discord message,
    /// a Matrix event, a Mastodon status, a Gotify notice.
    pub(crate) fn found(
        &self,
        back: Back<'_>,
        account: &Account,
        message: &Node<'_>,
    ) -> Option<Found> {
        match back {
            Back::Slack { place, .. } => self.slack_found(account, message, place),
            Back::Discord { .. } => self.discord_found(account, message),
            Back::Matrix { place, .. } => self.matrix_found(account, message, place),
            Back::Mastodon { .. } => self.mastodon_found(account, message),
            Back::Gotify { .. } => self.gotify_found(account, message),
        }
    }

    /// A Slack message of the channel `place` the bot `account` posted, by
    /// its app where the account names one, with the marker its metadata
    /// carries, whether it is pinned to that channel, and the thread it
    /// replies in.
    ///
    /// A message shared to several channels is pinned in each apart, and
    /// `pinned_to` names each it is pinned in
    /// (<https://docs.slack.dev/reference/objects/message-object/>), so it
    /// is pinned here only where that names the target's channel.
    fn slack_found(&self, account: &Account, message: &Node<'_>, place: &str) -> Option<Found> {
        let app = text_at(message, "app_id").filter(|app| app_id(app));
        let theirs = account.app().is_some_and(|own| app != Some(own));
        if theirs || !account.is(text_at(message, "bot_id")) {
            return None;
        }
        let ts = text_at(message, "ts").filter(|ts| shaped(Vendor::Slack, ts))?;
        let event = self.marking.replace('.', "_");
        let payload = at(message, "metadata")
            .filter(|metadata| text_at(metadata, "event_type") == Some(event.as_str()))
            .and_then(|metadata| at(&metadata, "event_payload"));
        let (marker, route) = carried(
            payload
                .as_ref()
                .and_then(|payload| text_at(payload, "marker")),
            payload
                .as_ref()
                .and_then(|payload| text_at(payload, "route")),
        );
        // A list of channels that is no list says nothing of where the
        // message is pinned, as a `pinned` that is no flag says nothing of a
        // Discord message.
        let pinned = match at(message, "pinned_to") {
            None => Some(false),
            Some(channels) => items(&channels)
                .map(|mut channels| channels.any(|channel| channel.as_str() == Some(place))),
        };
        let replies_to = text_at(message, "thread_ts")
            .filter(|root| *root != ts && shaped(Vendor::Slack, root))
            .map(ToOwned::to_owned);
        let system = text_at(message, "subtype").is_some_and(|kind| !SLACK_WRITTEN.contains(&kind));
        Some(Found {
            posted: Posted::found(Vendor::Slack, ts.to_owned(), None)
                .replying_in(replies_to.as_deref()),
            app: app.map(ToOwned::to_owned),
            marker,
            route,
            pinned,
            replies_to,
            crossposted: None,
            system,
            thread: None,
        })
    }

    /// A Discord message the bot `account` posted, with the marker its
    /// embed's link carries and whether it is pinned.
    fn discord_found(&self, account: &Account, message: &Node<'_>) -> Option<Found> {
        if !account.is(at(message, "author").and_then(|author| text_at(&author, "id"))) {
            return None;
        }
        let id = text_at(message, "id").filter(|id| shaped(Vendor::Discord, id))?;
        let (marker, route) = owned_mark(
            at(message, "embeds")
                .and_then(|embeds| items(&embeds)?.next())
                .and_then(|embed| text_at(&embed, "url"))
                .and_then(|url| self.marked_link(url)),
        );
        Some(Found {
            posted: Posted::found(Vendor::Discord, id.to_owned(), None),
            app: None,
            marker,
            route,
            pinned: flag(message, "pinned"),
            replies_to: None,
            crossposted: number(message, "flags").map(|flags| flags & DISCORD_CROSSPOSTED != 0),
            system: number(message, "type").is_some_and(|kind| !DISCORD_WRITTEN.contains(&kind)),
            thread: at(message, "thread")
                .and_then(|thread| found_thread(&thread, text_at(message, "timestamp"))),
        })
    }

    /// A message of the Matrix room `place` the user `account` sent, with
    /// the marker its content carries, and the thread it is in. An edit,
    /// which replaces another, and a redacted event, whose content is
    /// gone, are no message of their own.
    fn matrix_found(&self, account: &Account, event: &Node<'_>, place: &str) -> Option<Found> {
        if text_at(event, "type") != Some(MATRIX_MESSAGE) || !account.is(text_at(event, "sender")) {
            return None;
        }
        let id = text_at(event, "event_id").filter(|id| shaped(Vendor::Matrix, id))?;
        let content = at(event, "content")?;
        text_at(&content, "body")?;
        let relation = at(&content, "m.relates_to");
        let kind = relation
            .as_ref()
            .and_then(|relation| text_at(relation, "rel_type"));
        if kind == Some(MATRIX_REPLACE) {
            return None;
        }
        let replies_to = relation
            .as_ref()
            .filter(|_| kind == Some(MATRIX_THREAD))
            .and_then(|relation| text_at(relation, "event_id"))
            .filter(|root| shaped(Vendor::Matrix, root))
            .map(ToOwned::to_owned);
        let (marker, route) = carried(
            text_at(&content, &format!("{}.marker", self.marking)),
            text_at(&content, &format!("{}.route", self.marking)),
        );
        Some(Found {
            posted: Posted::found(Vendor::Matrix, id.to_owned(), Some(matrix_to(place, id)))
                .replying_in(replies_to.as_deref()),
            app: None,
            marker,
            route,
            pinned: None,
            replies_to,
            crossposted: None,
            system: false,
            thread: None,
        })
    }

    /// A status of the Mastodon account `account`, with the marker a link
    /// in its content carries, whether it is pinned to the profile, the
    /// status it replies to and its page.
    fn mastodon_found(&self, account: &Account, status: &Node<'_>) -> Option<Found> {
        if !account.is(at(status, "account").and_then(|owner| text_at(&owner, "id"))) {
            return None;
        }
        let id = text_at(status, "id").filter(|id| shaped(Vendor::Mastodon, id))?;
        let (marker, route) = owned_mark(text_at(status, "content").and_then(|html| {
            html.split("href=\"")
                .skip(1)
                .filter_map(|rest| rest.split('"').next())
                .find_map(|url| self.marked_link(url))
        }));
        let replies_to = text_at(status, "in_reply_to_id")
            .filter(|before| shaped(Vendor::Mastodon, before))
            .map(ToOwned::to_owned);
        let permalink = text_at(status, "url")
            .filter(|url| web(url))
            .map(ToOwned::to_owned);
        Some(Found {
            posted: Posted::found(Vendor::Mastodon, id.to_owned(), permalink),
            app: None,
            marker,
            route,
            pinned: flag(status, "pinned"),
            replies_to,
            crossposted: None,
            system: false,
            thread: None,
        })
    }
}

/// Where the page after the Slack page `root` begins, as its cursor names
/// it, where there is one.
pub(crate) fn slack_next(root: &Node<'_>) -> Option<Cursor> {
    at(root, "response_metadata")
        .and_then(|metadata| text_at(&metadata, "next_cursor"))
        .filter(|cursor| !cursor.is_empty())
        .map(Cursor::new)
}

/// Where the page after the Matrix page `root` begins: the token its `end`
/// names. A homeserver names one for as long as the room may hold more,
/// and a page of no events is not the room's last
/// (<https://spec.matrix.org/latest/client-server-api/#get_matrixclientv3roomsroomidmessages>).
/// A page that ends at the token it starts at leads nowhere: asked for
/// from there, it is answered alike, so it names no page after it.
fn matrix_next(root: &Node<'_>) -> Option<Cursor> {
    text_at(root, "end")
        .filter(|end| !end.is_empty() && text_at(root, "start") != Some(*end))
        .map(Cursor::new)
}

/// The marker `marker` and the route `route` beside it, each where it is
/// written as a marker is, the route read only where the marker is.
fn carried(marker: Option<&str>, route: Option<&str>) -> (Option<String>, Option<String>) {
    let Some(marker) = marker.filter(|marker| marker_value(marker)) else {
        return (None, None);
    };
    let route = route
        .filter(|route| marker_value(route))
        .map(ToOwned::to_owned);
    (Some(marker.to_owned()), route)
}

/// The marker and the route of a link's fragment, as
/// [`Target::marked_link`] reads them, owned.
fn owned_mark(mark: Option<(&str, Option<&str>)>) -> (Option<String>, Option<String>) {
    mark.map_or((None, None), |(marker, route)| {
        (Some(marker.to_owned()), route.map(ToOwned::to_owned))
    })
}

/// The member `name` of the object `node`, where it is `true` or `false`.
pub(crate) fn flag(node: &Node<'_>, name: &str) -> Option<bool> {
    match at(node, name)?.value() {
        Value::Bool(flag) => Some(flag),
        _ => None,
    }
}

/// The Discord thread `thread`, a channel, as a message that opened it
/// describes it, the message written at `written` where that is given.
pub(crate) fn found_thread(thread: &Node<'_>, written: Option<&str>) -> Option<FoundThread> {
    let id = text_at(thread, "id").filter(|id| shaped(Vendor::Discord, id))?;
    let metadata = at(thread, "thread_metadata");
    let said = |name: &str| {
        metadata
            .as_ref()
            .and_then(|metadata| flag(metadata, name))
            .unwrap_or(false)
    };
    let opened = metadata
        .as_ref()
        .and_then(|metadata| text_at(metadata, "create_timestamp"))
        .or(written)
        .and_then(|at| at.parse::<Timestamp>().ok());
    Some(FoundThread {
        id: id.to_owned(),
        opened,
        archived: said("archived"),
        locked: said("locked"),
    })
}

/// Where the page after `page` begins, where `page` is full: before its
/// last, oldest, message, whose id is written as `vendor` writes one.
pub(crate) fn oldest(page: &Node<'_>, full: usize, vendor: Vendor) -> Option<Cursor> {
    let (count, last) = items(page)?.fold((0_usize, None), |(count, _), message| {
        (count.saturating_add(1), Some(message))
    });
    if count < full {
        return None;
    }
    last.as_ref()
        .and_then(|last| text_at(last, "id"))
        .filter(|id| shaped(vendor, id))
        .map(Cursor::new)
}

/// Where a target reads its messages back from: its API's base, and the
/// channel or the room, or the server's base.
#[derive(Clone, Copy)]
pub(crate) enum Back<'t> {
    Slack { base: &'t str, place: &'t str },
    Discord { base: &'t str, place: &'t str },
    Matrix { base: &'t str, place: &'t str },
    Mastodon { base: &'t str },
    Gotify { base: &'t str },
}

pub(crate) mod notices;
mod topic;

pub use notices::PAGE_NOTICES;
pub use topic::MOST_TOPIC_BYTES;

#[cfg(test)]
mod tests;
