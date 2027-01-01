//! A Gotify server's notices read back.
//!
//! Gotify keeps every notice until someone deletes it, and gives a user's
//! own newest first, a page at a time, of every application or of one
//! (`GET /message` and `GET /application/{id}/message`,
//! <https://gotify.net/api-docs>). It asks for a client's token there, and
//! refuses an application's, which is what a notice is posted with
//! (<https://gotify.net/docs/pushmsg>). So a target that reads its notices
//! back holds one of each.

use lunarlight_json::Node;
use lunarlight_secret::Secret;

use super::{Account, Cursor, Found, at, carried, number, text_at};
use crate::answer::{Posted, shaped};
use crate::error::{Error, Kind};
use crate::target::Target;
use crate::vendor::Vendor;

/// How many notices a page of a Gotify server's history asks for. Gotify
/// gives 1 to 200 (<https://gotify.net/api-docs>) and bounds no notice's
/// length, so a page asks for fewer than it may: each notice then has some
/// 80 KiB of the [`MOST_PAGE_BYTES`](crate::MOST_PAGE_BYTES) a page is read
/// within, where a page of 200 would be refused over notices of 20.
pub const PAGE_NOTICES: usize = 50;

/// What a marker is kept under in a notice's extras, after the name posts
/// are marked under: Gotify asks for a key of a namespace, `::` and an
/// action, and leaves those outside its own namespaces to whoever posts
/// (<https://gotify.net/docs/msgextras>).
const MARK: &str = "::mark";

impl Account {
    /// The account of a whole Gotify server, which names no application:
    /// [`history`](Target::history) finds the notices of every one the
    /// client token's user has, newest first, each with the
    /// [`app`](Found::app) that posted it, and an application knows its
    /// own by their [`marker`](Found::marker).
    ///
    /// The notices of one application alone are found for the account
    /// [`kept`](Self::kept) under that application's id, a number.
    #[must_use]
    pub const fn of_server() -> Self {
        Self::unnamed(Vendor::Gotify)
    }
}

impl Target {
    /// The same Gotify server, its notices read back with `token`, a
    /// client's (<https://gotify.net/api-docs>). It is another token than
    /// the application's a notice is posted with, which reads nothing. Each
    /// is carried by the requests it is for alone, in the same header, and
    /// no `Debug` shows either.
    ///
    /// ```
    /// use lunarlight_chat::{Account, Target};
    /// use lunarlight_secret::Secret;
    ///
    /// let posts = Secret::new("an-application".to_owned());
    /// let reads = Secret::new("a-client".to_owned());
    /// let target = Target::gotify("https://push.example", posts)?.reading_with(reads)?;
    /// let request = target.history(&Account::of_server(), None)?;
    /// assert_eq!(
    ///     request.url.expose().as_str(),
    ///     "https://push.example/message?limit=50"
    /// );
    /// assert!(!format!("{target:?}{request:?}").contains("a-client"));
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is no Gotify server, which
    /// reads with the token it posts with; [`Kind::BadToken`] as
    /// [`slack`](Self::slack).
    pub fn reading_with(self, token: Secret<String>) -> Result<Self, Error> {
        if self.vendor != Vendor::Gotify {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        let reader = Some(crate::target::carried(token, self.vendor)?);
        Ok(Self { reader, ..self })
    }

    /// The key of a notice's extras its marker is kept under: the name
    /// posts are marked under, and [`MARK`].
    pub(crate) fn notice_mark(&self) -> String {
        format!("{}{MARK}", self.marking)
    }

    /// Holds `account` to one of Gotify's: a whole server's, or that of an
    /// application, by its id.
    ///
    /// # Errors
    ///
    /// [`Kind::BadId`] where it is another vendor's, or its id is no
    /// number.
    pub(super) fn of_gotify(&self, account: &Account) -> Result<(), Error> {
        let one = account
            .id()
            .is_none_or(|application| shaped(Vendor::Gotify, application));
        if one && account.vendor == Vendor::Gotify {
            Ok(())
        } else {
            Err(Error::of(Kind::BadId, self.vendor))
        }
    }

    /// The notice `message`, where the application `account` names posted
    /// it, or any where it names none, with the marker its extras carry.
    pub(super) fn gotify_found(&self, account: &Account, message: &Node<'_>) -> Option<Found> {
        let app = number(message, "appid")?.to_string();
        if account.id().is_some_and(|own| own != app) {
            return None;
        }
        let id = number(message, "id")?.to_string();
        let mark = at(message, "extras").and_then(|extras| at(&extras, &self.notice_mark()));
        let (marker, route) = carried(
            mark.as_ref().and_then(|mark| text_at(mark, "marker")),
            mark.as_ref().and_then(|mark| text_at(mark, "route")),
        );
        Some(Found {
            posted: Posted::found(Vendor::Gotify, id, None),
            app: Some(app),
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
}

/// The path, below a Gotify server, of the notices `account` names: those
/// of one application, or all of them.
pub(super) fn path(account: &Account) -> String {
    account
        .id()
        .map(|application| format!("/application/{application}"))
        .unwrap_or_default()
}

/// Where the page after the one `paging` describes begins: before its
/// oldest notice, whose id is its `since`, where it names a next page. Its
/// `next` is the same place as a path, or as a whole URL on an older
/// server, and is not followed: where a request goes is not an answer's to
/// say. A `since` of 0 is none, as Gotify reads it as the newest page,
/// which would be read round and round.
pub(super) fn next(paging: &Node<'_>) -> Option<Cursor> {
    let more = text_at(paging, "next").is_some_and(|next| !next.is_empty());
    number(paging, "since")
        .filter(|since| more && *since != 0)
        .map(|since| Cursor::new(&since.to_string()))
}

/// The `since` that asks for the notice `id` first, where it is there:
/// Gotify gives the notices whose id is less than it, newest first, and
/// reads none by its id alone. Nothing where no number is past `id`.
pub(crate) fn since(id: &str) -> Option<u64> {
    id.parse::<u64>().ok()?.checked_add(1)
}

#[cfg(test)]
mod tests;
