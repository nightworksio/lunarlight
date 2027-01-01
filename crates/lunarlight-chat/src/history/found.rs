//! A message of the account's own, as the page of history it is on says it.

use lunarlight_json::Node;

use super::{DISCORD_PINNED, Found, FoundThread, found_thread, number};
use crate::answer::Posted;
use crate::vendor::Vendor;

impl Found {
    /// The message, as an answer to its post names it.
    #[must_use]
    pub const fn posted(&self) -> &Posted {
        &self.posted
    }

    /// The marker it was posted with under the target's name, where it was
    /// posted with one: of a Mastodon status whose links carry several, the
    /// last, which is the post's own link.
    #[must_use]
    pub fn marker(&self) -> Option<&str> {
        self.marker.as_deref()
    }

    /// The markers the other links in a Mastodon status carry, in the order
    /// they stand in.
    #[must_use]
    pub fn linked(&self) -> &[String] {
        &self.linked
    }

    /// Whether it carries `marker` under the target's name: its own, or that
    /// of another link in a Mastodon status, whose text may lead to a page
    /// another post is marked on.
    #[must_use]
    pub fn carries(&self, marker: &str) -> bool {
        self.marker() == Some(marker) || self.linked().iter().any(|linked| linked == marker)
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
            linked: Vec::new(),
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
