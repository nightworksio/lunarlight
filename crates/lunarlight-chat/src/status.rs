//! A Mastodon status whose text the caller wrote itself: posted, in reply
//! to another or by itself, and edited.
//!
//! A [`Post`](crate::Post) is Markdown, which a status shows none of, so it
//! is written anew as plain text, cut and headed. An application that
//! writes its statuses itself, by rules of its own, has its text already.
//! So such a text is one status, never cut and never read as Markdown, and
//! its language, its warning and who sees it are those its [`Statuses`]
//! name.

use std::borrow::Cow;

use lunarlight_http::{IdempotencyKey, Method, Request};
use lunarlight_json::New;

use crate::act::{mastodon_status, under};
use crate::answer::Posted;
use crate::error::{Error, Kind};
use crate::target::{Statuses, Target};
use crate::write::status_counted;

/// A status whose text is already written, with how it is shown and the
/// status it replies to.
///
/// ```
/// use lunarlight_chat::{Posted, Statuses, Vendor, Visibility, WrittenStatus};
///
/// let shown = Statuses::new()
///     .visibility(Visibility::Unlisted)
///     .language("en")?;
/// let before = Posted::kept(Vendor::Mastodon, "109372843234")?;
/// let status = WrittenStatus::new("2.0 is out", &shown).replying_to(&before);
/// assert_eq!(status.text(), "2.0 is out");
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WrittenStatus<'a> {
    text: &'a str,
    shown: &'a Statuses,
    before: Option<&'a Posted>,
    vouched: bool,
}

impl<'a> WrittenStatus<'a> {
    /// The status `text`, in the language, behind the warning and seen by
    /// those `shown` says, whatever the target's own statuses are.
    #[must_use]
    pub const fn new(text: &'a str, shown: &'a Statuses) -> Self {
        Self {
            text,
            shown,
            before: None,
            vouched: false,
        }
    }

    /// The same status, in reply to `before`, whose id may be an
    /// [unusual](Posted::unusual_id) one: it is written into the request's
    /// JSON alone, which escapes it, and never into an address.
    #[must_use]
    pub const fn replying_to(self, before: &'a Posted) -> Self {
        Self {
            before: Some(before),
            ..self
        }
    }

    /// The same status, the link it ends with the caller's own, which
    /// carries the marker the target reads the status back by, and is posted
    /// as it is written.
    ///
    /// A status is known by the marker its last link carries, and a text
    /// that quotes a stranger may hold the link of another post. So each
    /// other link that carries one, and without this the last as well, has
    /// the `-` of its marker written `~`, as in the text of every post, and
    /// not another byte of the text is changed.
    ///
    /// The text must end with the link and nothing after it, white space or
    /// the start of the text before it, and it is refused where it does not:
    /// a mention or a stranger's link that stood last would be read in its
    /// place.
    #[must_use]
    pub const fn vouching_for_its_last_link(self) -> Self {
        Self {
            vouched: true,
            ..self
        }
    }

    /// The status's text.
    #[must_use]
    pub const fn text(&self) -> &'a str {
        self.text
    }

    /// The text as `target` posts it.
    fn posted(&self, target: &Target) -> Result<Cow<'a, str>, Error> {
        if !self.vouched {
            return Ok(target.unclaimed(self.text));
        }
        let before = self
            .text
            .trim_end_matches(|letter: char| !letter.is_whitespace());
        let own = self
            .text
            .strip_prefix(before)
            .filter(|link| target.marks(link))
            .ok_or_else(|| Error::of(Kind::BadMarker, target.vendor))?;
        Ok(Cow::Owned([&*target.unclaimed(before), own].concat()))
    }
}

impl Target {
    /// The request that posts `status` to the Mastodon account, under `key`
    /// where the caller gives one: its `Idempotency-Key`, as it is written,
    /// so that the same status sent again under it is posted once
    /// (<https://docs.joinmastodon.org/methods/statuses/#create>). Its
    /// answer is read by [`read`](Self::read).
    ///
    /// The text is one status, never cut, and a text of nothing is the
    /// server's to refuse. How long a status may be is the server's to say
    /// too, as [`StatusLimits`](crate::StatusLimits) reads it: it counts a
    /// web address by rules of its own, so a text is held here to the
    /// target's own bound of a whole message alone, where it sets one.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Mastodon account;
    /// [`Kind::BadId`] where the status replied to is another vendor's or
    /// has no id; [`Kind::BadMarker`] where the text is
    /// [vouched for](WrittenStatus::vouching_for_its_last_link) and ends
    /// with no link that carries a marker of the target's;
    /// [`Kind::TooNarrow`], with the [`sizes`](Error::sizes), past the
    /// target's own bound.
    pub fn status_written(
        &self,
        status: &WrittenStatus<'_>,
        key: Option<&IdempotencyKey>,
    ) -> Result<Request, Error> {
        let base = self.mastodon_server()?;
        let before = status
            .before
            .map(|before| before.unusual_id().map_or_else(|| self.aimed(before), Ok))
            .transpose()?;
        let text = self.held_status(status)?;
        let body = post_body(status.shown, &text, before);
        let request = under(Method::Post, base, "api/v1/statuses");
        let request = match key {
            Some(key) => request.idempotent(key),
            None => request,
        };
        Ok(self.sent(request, Some(body)))
    }

    /// The request that makes `message`, a status of the Mastodon account,
    /// say `status` in its place
    /// (<https://docs.joinmastodon.org/methods/statuses/#edit>).
    ///
    /// Mastodon edits neither who sees a status nor what it replies to, so
    /// neither is sent. A warning is sent where `status` has one, and where
    /// it has none nothing is said of it, so what becomes of one that was
    /// there is the server's: an [`edit`](Self::edit) of a post says the
    /// empty one that takes it away.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`], [`Kind::BadMarker`] and [`Kind::TooNarrow`]
    /// as [`status_written`](Self::status_written), and [`Kind::BadId`]
    /// where `message` is another vendor's or has no id, as one whose id is
    /// [unusual](Posted::unusual_id) has none: it would go into a path.
    pub fn status_rewritten(
        &self,
        message: &Posted,
        status: &WrittenStatus<'_>,
    ) -> Result<Request, Error> {
        let base = self.mastodon_server()?;
        let path = mastodon_status(self.aimed(message)?)?;
        let text = self.held_status(status)?;
        let body = edit_body(status.shown, &text, None);
        let request = under(Method::Put, base, &path);
        Ok(self.sent(request, Some(body)))
    }

    /// The text of `status` as it is posted, held to the target's own bound
    /// of a whole message where it sets one.
    fn held_status<'s>(&self, status: &WrittenStatus<'s>) -> Result<Cow<'s, str>, Error> {
        let text = status.posted(self)?;
        let count = status_counted(status.shown, &text);
        match self.limits.most_message() {
            Some(most) if count > most => {
                Err(Error::of(Kind::TooNarrow, self.vendor).sized(count, most))
            }
            _ => Ok(text),
        }
    }
}

/// A status posted: its `text`, its language and its warning where `shown`
/// names them, who sees it, and the status it replies to, `before`.
pub(crate) fn post_body(shown: &Statuses, text: &str, before: Option<&str>) -> String {
    let mut members = worded(shown, text, None);
    members.push(("visibility", New::String(shown.seen_by().name())));
    if let Some(before) = before {
        members.push(("in_reply_to_id", New::String(before)));
    }
    New::Object(members).compact()
}

/// A status as an edit makes it: its `text`, its language and its warning,
/// or `unwarned` in the warning's place where it has none.
pub(crate) fn edit_body(shown: &Statuses, text: &str, unwarned: Option<&str>) -> String {
    New::Object(worded(shown, text, unwarned)).compact()
}

/// What a status posted and one edited both say: its `text`, its language,
/// and its warning or else `unwarned`, each where there is one.
fn worded<'s>(
    shown: &'s Statuses,
    text: &'s str,
    unwarned: Option<&'s str>,
) -> Vec<(&'static str, New<'s>)> {
    let mut members = vec![("status", New::String(text))];
    if let Some(language) = shown.language_code() {
        members.push(("language", New::String(language)));
    }
    if let Some(warning) = shown.content_warning().or(unwarned) {
        members.push(("spoiler_text", New::String(warning)));
    }
    members
}

#[cfg(test)]
mod tests;
