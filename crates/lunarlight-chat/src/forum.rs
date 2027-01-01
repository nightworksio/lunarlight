//! What is done to a Discord forum's threads and to an announcement: a
//! thread opened, renamed, archived or locked, and a message crossposted.
//!
//! Discord names a thread opened from a message, and the thread a forum
//! post opens, by the id of that message
//! (<https://discord.com/developers/docs/topics/threads>), so a message
//! whose thread has its own id opened it. In a forum that message is the
//! thread's first, and is in it; in any other channel the thread hangs
//! under the message, which is in the channel. A message whose thread has
//! another id was posted into that thread.

use lunarlight_http::{Method, Request, Response};
use lunarlight_json::New;

use crate::act::{Act, segment, under};
use crate::answer::Posted;
use crate::error::{Error, Kind};
use crate::target::{ArchiveAfter, Target, Way};
use crate::thread::Thread;
use crate::vendor::{MOST_DISCORD_THREAD_NAME_CHARS, Vendor};

/// Discord's code of a message to crosspost that is crossposted, `40033`,
/// `This message has already been crossposted`
/// (<https://discord.com/developers/docs/topics/opcodes-and-status-codes#json-json-error-codes>).
pub(crate) const DISCORD_CROSSPOSTED: &str = "40033";
/// Discord's code of a message a thread is opened from that has one,
/// `160004`, `A thread has already been created for this message` (same
/// page).
pub(crate) const DISCORD_OPENED: &str = "160004";
/// The flag of a forum post pinned to the top of its forum
/// (<https://discord.com/developers/docs/resources/channel#channel-object-channel-flags>,
/// `PINNED`, `1 << 1`).
const PINNED_FLAG: u8 = 2;
/// A thread's flags with none set: a forum post unpinned.
const NO_FLAG: u8 = 0;

impl Target {
    /// The request that crossposts `message`, posted by the bot to an
    /// announcement channel, to every channel that follows it
    /// (<https://discord.com/developers/docs/resources/message#crosspost-message>).
    /// A message crossposted already is read as done by
    /// [`read_act`](Self::read_act) with [`Act::Crosspost`].
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Discord bot: a
    /// webhook crossposts nothing; [`Kind::BadId`] where `message` is
    /// another vendor's or has no id.
    pub fn crosspost(&self, message: &Posted) -> Result<Request, Error> {
        let (base, place) = self.discord_bot()?;
        let id = self.aimed(message)?;
        let path = format!(
            "channels/{}/messages/{}/crosspost",
            segment(self.vendor, place)?,
            segment(self.vendor, id)?
        );
        Ok(self.sent(under(Method::Post, base, &path), None))
    }

    /// The request that opens a thread named `name` under `message`,
    /// posted by the bot to a channel that is not a forum
    /// (<https://discord.com/developers/docs/resources/channel#start-thread-from-message>),
    /// archived after the target's [`archived_after`](Self::archived_after)
    /// where it names one and the channel's own default where not. Its
    /// answer is read by [`read_opened`](Self::read_opened).
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Discord bot, or
    /// posts into a forum, where each post is a thread already;
    /// [`Kind::BadId`] as [`crosspost`](Self::crosspost);
    /// [`Kind::BadName`] where `name` is not one Discord takes: blank,
    /// longer than [`MOST_DISCORD_THREAD_NAME_CHARS`], or holding a
    /// control character.
    pub fn open_thread(&self, message: &Posted, name: &str) -> Result<Request, Error> {
        let (base, place) = self.discord_bot()?;
        if self.forum {
            return Err(Error::of(Kind::Unsupported, self.vendor));
        }
        let id = self.aimed(message)?;
        let name = self.thread_name(name)?;
        let minutes = self.archive.map(ArchiveAfter::minutes);
        let mut members = vec![("name", New::String(name))];
        if let Some(minutes) = minutes {
            members.push(("auto_archive_duration", New::from(minutes)));
        }
        let path = format!(
            "channels/{}/messages/{}/threads",
            segment(self.vendor, place)?,
            segment(self.vendor, id)?
        );
        Ok(self.sent(
            under(Method::Post, base, &path),
            Some(New::Object(members).compact()),
        ))
    }

    /// What `response`, the answer to the request
    /// [`open_thread`](Self::open_thread) wrote for `message`, says:
    /// `message`, with the thread opened under it, which Discord names by
    /// the message's id where its answer names none. A message that has a
    /// thread already, which Discord refuses as `160004`, is answered with
    /// that thread, so a request sent again after its answer was lost
    /// finds its work done.
    ///
    /// # Errors
    ///
    /// As [`read`](Self::read), and as [`crosspost`](Self::crosspost).
    pub fn read_opened(&self, message: &Posted, response: &Response) -> Result<Posted, Error> {
        self.discord_bot()?;
        let id = self.aimed(message)?;
        let opened = match self.read(response) {
            Ok(thread) => thread.id().map(ToOwned::to_owned),
            Err(error) if self.already(Act::OpenThread, &error) => None,
            Err(error) => return Err(error),
        };
        Posted::kept_in_thread(self.vendor, id, opened.as_deref().unwrap_or(id))
    }

    /// The request that renames the thread `message` is in or opened to
    /// `name`
    /// (<https://discord.com/developers/docs/resources/channel#modify-channel>).
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] for a target that is not a Discord bot;
    /// [`Kind::Unthreaded`] where `message` names no thread and the target
    /// is not a forum, where a post's first message names its own;
    /// [`Kind::BadName`] as [`open_thread`](Self::open_thread).
    pub fn rename_thread(&self, message: &Posted, name: &str) -> Result<Request, Error> {
        let (base, thread) = self.thread_acted(message)?;
        let name = self.thread_name(name)?;
        self.changed(
            base,
            thread,
            New::Object(vec![("name", New::String(name))]).compact(),
        )
    }

    /// The request that archives the thread `message` is in or opened: it
    /// leaves the channel's list of active threads, and opens again where
    /// anyone writes in it.
    ///
    /// # Errors
    ///
    /// As [`rename_thread`](Self::rename_thread), but for the name.
    pub fn archive_thread(&self, message: &Posted) -> Result<Request, Error> {
        let (base, thread) = self.thread_acted(message)?;
        self.changed(base, thread, archiving())
    }

    /// The requests that lock the thread `message` is in or opened, in
    /// order: it is opened and locked, which Discord takes of a thread that
    /// is not archived alone, then archived again, so that no one but a
    /// moderator opens it by writing in it.
    ///
    /// # Errors
    ///
    /// As [`archive_thread`](Self::archive_thread).
    pub fn lock_thread(&self, message: &Posted) -> Result<Vec<Request>, Error> {
        let (base, thread) = self.thread_acted(message)?;
        let locked = New::Object(vec![
            ("archived", New::Bool(false)),
            ("locked", New::Bool(true)),
        ])
        .compact();
        Ok(vec![
            self.changed(base, thread, locked)?,
            self.changed(base, thread, archiving())?,
        ])
    }

    /// The request that pins the forum post `message` opened to the top of
    /// its forum, or unpins it where `act` is [`Act::Unpin`]: Discord pins
    /// a forum's post by its thread's flags, not by its message.
    pub(crate) fn forum_pinned(&self, message: &Posted, act: Act) -> Result<Request, Error> {
        let (base, thread) = self.thread_acted(message)?;
        let flag = if act == Act::Pin {
            PINNED_FLAG
        } else {
            NO_FLAG
        };
        self.changed(
            base,
            thread,
            New::Object(vec![("flags", New::from(flag))]).compact(),
        )
    }

    /// The thread `message` is in, where it is not the channel of this
    /// target, which is Discord's: in a forum, the thread its post opened,
    /// named by its first message's id where `message` names none;
    /// elsewhere, the thread it was posted into, and not one opened under
    /// it.
    pub(crate) fn thread_of<'m>(&self, message: &'m Posted) -> Option<&'m str> {
        let id = message.id();
        match message.thread() {
            Some(thread) if self.forum || Some(thread) != id => Some(thread),
            Some(_) => None,
            None => id.filter(|_| self.forum),
        }
    }

    /// The thread an act on a thread is done to: the one `message` is in or
    /// opened, by a Discord bot.
    /// The bot's API too, where the thread is reached.
    fn thread_acted<'t, 'm>(&'t self, message: &'m Posted) -> Result<(&'t str, &'m str), Error> {
        let base = self.discord_api()?;
        let id = self.aimed(message)?;
        let thread = message
            .thread()
            .or_else(|| self.forum.then_some(id))
            .ok_or_else(|| Error::of(Kind::Unthreaded, self.vendor))?;
        Ok((base, thread))
    }

    /// The request to the API at `base` that changes the thread `thread`
    /// as `body` says.
    fn changed(&self, base: &str, thread: &str, body: String) -> Result<Request, Error> {
        let path = format!("channels/{}", segment(self.vendor, thread)?);
        Ok(self.sent(under(Method::Patch, base, &path), Some(body)))
    }

    /// The API's base and the channel of a Discord bot.
    pub(crate) fn discord_bot(&self) -> Result<(&str, &str), Error> {
        self.tokened()?;
        match (&self.way, self.vendor) {
            (Way::Api { base, place, .. }, Vendor::Discord) => Ok((base, place)),
            _ => Err(Error::of(Kind::Unsupported, self.vendor)),
        }
    }

    /// `name`, where Discord takes it as a thread's.
    fn thread_name<'n>(&self, name: &'n str) -> Result<&'n str, Error> {
        nameable(name)
            .then_some(name)
            .ok_or_else(|| Error::of(Kind::BadName, self.vendor))
    }
}

impl Thread {
    /// The same thread, the forum post its first message opens named
    /// `name` in place of the post's title: a forum lists its posts by
    /// their names, and what names a post there may be other than what
    /// heads its embed, which keeps the title. A bot's first message
    /// starts the thread under the name, and a webhook's names it as
    /// `thread_name`. A message edited names no thread, so a post is
    /// renamed by [`rename_thread`](Target::rename_thread).
    ///
    /// The name is counted in none of Discord's limits. A caller that
    /// holds a whole message to a bound of its own
    /// ([`Limits::message`](crate::Limits::message)) leaves room in it for
    /// the name.
    ///
    /// # Errors
    ///
    /// [`Kind::Unsupported`] where the thread was not cut for a Discord
    /// [`forum`](Target::forum), and so opens no thread;
    /// [`Kind::BadName`] as [`open_thread`](Target::open_thread).
    pub fn named(mut self, name: &str) -> Result<Self, Error> {
        let vendor = self.head.vendor;
        if self.head.thread.is_none() {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        if !nameable(name) {
            return Err(Error::of(Kind::BadName, vendor));
        }
        self.head.thread = Some(name.to_owned());
        Ok(self)
    }
}

/// Whether Discord takes `name` as a thread's: not blank, at most
/// [`MOST_DISCORD_THREAD_NAME_CHARS`] characters, none of them a control
/// character
/// (<https://discord.com/developers/docs/resources/channel#start-thread-in-forum-or-media-channel>).
fn nameable(name: &str) -> bool {
    !name.trim().is_empty()
        && name.chars().count() <= MOST_DISCORD_THREAD_NAME_CHARS
        && !name.chars().any(char::is_control)
}

/// A thread's change to archived.
fn archiving() -> String {
    New::Object(vec![("archived", New::Bool(true))]).compact()
}

#[cfg(test)]
mod tests;
