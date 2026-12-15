//! A post cut into the messages a vendor takes, each measured as it is
//! sent.

use jiff::Timestamp;
use lunarlight_crypto::{Framing, Parts};
use lunarlight_http::IdempotencyKey;
use lunarlight_markdown::chat::{Measure, Message, Part};
use unicode_segmentation::UnicodeSegmentation;

use crate::button::Button;
use crate::error::{Error, Kind};
use crate::mention::{self, Mention};
use crate::post::Post;
use crate::target::{Target, Way};
use crate::vendor::{
    MOST_DISCORD_CONTENT_CHARS, MOST_DISCORD_EMBED_CHARS, MOST_DISCORD_THREAD_NAME_CHARS,
    MOST_SLACK_SECTION_CHARS, Vendor,
};
use crate::write::{self, Ids};

/// What a title that is cut short ends with.
pub(crate) const ELLIPSIS: &str = "\u{2026}";

/// The tag each message's key is drawn under, from the post's key and the
/// message's place.
const PART_KEY: &str = "lunarlight-chat/part/1";

/// What a thread's messages share: the title, as it is written plain and
/// in the vendor's markup, the link, and what the vendor shows beside them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Head {
    /// The vendor it is written for.
    pub(crate) vendor: Vendor,
    /// The title, shortened to its limit, as it reads.
    pub(crate) plain: String,
    /// The title shown as it is in the vendor's markup.
    pub(crate) title: Message,
    /// The link, as it is given and as it is written in the vendor's
    /// markup.
    pub(crate) link: Option<(String, Message)>,
    /// The colour, as `0xRRGGBB`.
    pub(crate) color: Option<u32>,
    /// The time of what is told.
    pub(crate) time: Option<Timestamp>,
    /// Whom the first message mentions, each held to the vendor.
    pub(crate) mentions: Vec<Mention>,
    /// The post's marker, where the first message carries it.
    pub(crate) marker: Option<String>,
    /// The post's route, where the first message carries it beside the
    /// marker.
    pub(crate) route: Option<String>,
    /// The name of the thread the first message opens, where the target
    /// is a Discord forum.
    pub(crate) thread: Option<String>,
    /// The buttons the first message carries, each held to the vendor.
    pub(crate) buttons: Vec<Button>,
}

/// The text of one message in the vendor's markup, and its HTML where the
/// vendor reads HTML beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Text(Message);

impl Text {
    /// The text `message` is.
    fn of(message: &Message) -> Self {
        Self(message.clone())
    }

    /// The text, in the vendor's markup.
    pub(crate) fn body(&self) -> &str {
        self.0.body()
    }

    /// The HTML beside it, where there is one.
    pub(crate) fn html(&self) -> Option<&str> {
        self.0.html()
    }

    /// Its length as `measure` counts it, its HTML with it.
    fn size(&self, measure: Measure) -> usize {
        self.0.size(measure)
    }

    /// The same text, ended with `…` to say that more was cut off: after
    /// its last character, or on a line of its own after a code block's
    /// closing fence, which no other character may follow; in the HTML
    /// inside its last paragraph, or as a paragraph of its own.
    fn ended(&self) -> Self {
        let fenced = self
            .body()
            .lines()
            .next_back()
            .is_some_and(|line| line.starts_with("```"));
        let body = if fenced || self.body().is_empty() {
            [self.body(), ELLIPSIS]
                .into_iter()
                .filter(|piece| !piece.is_empty())
                .collect::<Vec<_>>()
                .join("\n")
        } else {
            format!("{}{ELLIPSIS}", self.body())
        };
        let html = self.html().map(|html| {
            let html = html.trim_end();
            match html.strip_suffix("</p>") {
                Some(open) => format!("{open}{ELLIPSIS}</p>"),
                None => format!("{html}<p>{ELLIPSIS}</p>"),
            }
        });
        Self(Message::from_parts(body, html))
    }
}

/// A post cut into the messages a vendor takes: the first carries its title
/// and its link, and each after it continues its text.
///
/// [`Target::request`] writes the request for each, in order. Each was
/// measured, when it was cut, as it is sent, with the longest id of an
/// earlier message the vendor gives in its place, so no request written
/// from it is longer than its limits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Thread {
    pub(crate) head: Head,
    pub(crate) parts: Vec<Text>,
    pub(crate) key: Option<IdempotencyKey>,
}

impl Thread {
    /// The vendor it was cut for.
    #[must_use]
    pub const fn vendor(&self) -> Vendor {
        self.head.vendor
    }

    /// How many messages it is: one at least.
    #[must_use]
    pub fn len(&self) -> usize {
        self.parts.len()
    }

    /// Whether it has no message, which a thread never is: a post of no
    /// text is one message, its title.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        false
    }

    /// The text of message `index` in the vendor's markup, the title and
    /// the link aside.
    #[must_use]
    pub fn text(&self, index: usize) -> Option<&str> {
        self.parts.get(index).map(Text::body)
    }

    /// The title, shortened where it was longer than its limit, as it
    /// reads.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.head.plain
    }

    /// The name of the thread its first message opens, where it was cut
    /// for a Discord [`forum`](Target::forum): the title as it reads,
    /// shortened to
    /// [`MOST_DISCORD_THREAD_NAME_CHARS`](crate::MOST_DISCORD_THREAD_NAME_CHARS).
    #[must_use]
    pub fn thread_name(&self) -> Option<&str> {
        self.head.thread.as_deref()
    }

    /// Whether its first message carries the post's route beside its
    /// marker.
    #[must_use]
    pub fn routed(&self) -> bool {
        self.head.route.is_some()
    }

    /// Whether its first message carries the post's marker, which only a
    /// target that reads its history back writes.
    #[must_use]
    pub fn marked(&self) -> bool {
        self.head.marker.is_some()
    }

    /// The key message `index` is sent under, where the post has a key: the
    /// first 32 hexadecimal digits of a SHA-256 of the post's key and the
    /// message's place, so that each message is taken once and no two
    /// messages are taken for one.
    pub(crate) fn part_key(&self, index: usize) -> Option<String> {
        let key = self.key.as_ref()?;
        let place = u64::try_from(index).unwrap_or(u64::MAX);
        Some(
            Parts::new(Framing::BigEndian, PART_KEY)
                .part(key.as_str())
                .part(place.to_be_bytes())
                .digest()
                .half_hex(),
        )
    }
}

impl Target {
    /// `post` written in the vendor's markup and cut into the messages it
    /// takes.
    ///
    /// The title is shortened to its limit, between graphemes, ending with
    /// `…` where it was cut. The text is cut as
    /// `lunarlight_markdown::chat` cuts it, between blocks where it can,
    /// then at a line, a word and a grapheme, into the fewest messages each
    /// within the [`Limits`](crate::Limits): its text within its bound, and
    /// the whole message, as it is sent, within the vendor's. The first
    /// message carries the title, the link and the post's mentions beside
    /// its text. A target that is [`single`](Target::single) keeps the
    /// first message alone, its text ended with `…` where the rest was cut
    /// off.
    ///
    /// # Errors
    ///
    /// [`Kind::Markdown`] where the Markdown is not read, as
    /// [`Error::markdown`] says; [`Kind::TooNarrow`] where the title cannot
    /// keep a grapheme beside its `…`, or a piece that is never cut, the
    /// title, the link, the mentions or a grapheme of the text, does not
    /// fit a message, or a forum post's thread cannot be named by a
    /// grapheme of its title beside its `…`; [`Kind::TooManyParts`] where
    /// the text takes more messages than the limits allow;
    /// [`Kind::BadMention`] and [`Kind::TooManyMentions`] where a mention
    /// is not one the vendor writes, or there are more than it takes;
    /// [`Kind::Unsupported`], [`Kind::TooManyButtons`] and
    /// [`Kind::BadButton`] where the post's buttons are not ones the target
    /// shows.
    pub fn cut(&self, post: &Post) -> Result<Thread, Error> {
        let vendor = self.vendor;
        let mentions = mention::held(post.mentions(), vendor)?;
        let buttons = self.held_buttons(post.buttons())?;
        let profile = vendor.profile().limits(self.limits.markdown_limits());
        let most = self.limits.most_title().unwrap_or_else(|| vendor.title());
        let plain = shortened(post.title(), most, vendor.measure())
            .ok_or_else(|| Error::of(Kind::TooNarrow, vendor))?;
        // A forum post opens a thread named by its title, which Discord
        // holds to fewer characters than an embed's title.
        let thread = self
            .forum
            .then(|| {
                shortened(&plain, MOST_DISCORD_THREAD_NAME_CHARS, Measure::Chars)
                    .ok_or_else(|| Error::of(Kind::TooNarrow, vendor))
            })
            .transpose()?;
        let marker = post
            .marked_as()
            .filter(|_| self.carries_marker(post.link_url()));
        let route = post.routed_as().filter(|_| marker.is_some());
        let link = post
            .link_url()
            .map(|url| {
                // Discord and Mastodon carry the marker on the link alone,
                // in place of its own fragment where the target says so.
                let url = match (marker, vendor) {
                    (Some(marker), Vendor::Discord | Vendor::Mastodon) => {
                        let page = url.split_once('#').map_or(url, |(page, _)| page);
                        let routed = route.map(|route| format!("{route}.")).unwrap_or_default();
                        format!("{page}#{}-{routed}{marker}", self.marking)
                    }
                    _ => url.to_owned(),
                };
                profile
                    .convert(&format!("<{url}>"))
                    .map(|written| (url, written))
            })
            .transpose()
            .map_err(|error| Error::unreadable(&error, vendor))?;
        let head = Head {
            vendor,
            title: profile.literal(&plain),
            plain,
            link,
            color: post.color_value(),
            time: post.at(),
            mentions,
            marker: marker.map(ToOwned::to_owned),
            route: route.map(ToOwned::to_owned),
            thread,
            buttons,
        };
        let key = post.idempotency_key().cloned();
        // One message alone keeps the room its `…` takes, and anything after
        // it, which is cut off, fits.
        let single = self.single;
        let fits = |text: &Text, part: Part| match (single, part) {
            (true, Part::First) => self.fits(&head, &text.ended(), true),
            (true, Part::Later) => true,
            (false, part) => self.fits(&head, text, part == Part::First),
        };
        let cut = profile
            .chunk_fitting(post.markdown(), |message, part| {
                fits(&Text::of(message), part)
            })
            .map_err(|error| Error::unreadable(&error, vendor))?;
        let mut parts: Vec<Text> = cut.iter().map(Text::of).collect();
        if single {
            let more = parts.len() > 1;
            parts.truncate(1);
            if more {
                parts = parts.iter().map(Text::ended).collect();
            }
        }
        // A text of nothing is one part the cut never measures, so each part
        // is held to its bounds once more, as it is sent.
        let measured = parts
            .iter()
            .enumerate()
            .all(|(index, part)| self.fits(&head, part, index == 0));
        if !measured {
            return Err(Error::of(Kind::TooNarrow, vendor));
        }
        let most = self.limits.most_parts();
        if parts.len() > most {
            return Err(Error::of(Kind::TooManyParts, vendor).sized(parts.len(), most));
        }
        Ok(Thread { head, parts, key })
    }

    /// Whether a post that leads to `link` carries its marker to this
    /// target where it reads it back: Slack's Web API in a message's
    /// metadata, Matrix in an event's content, a Discord bot and Mastodon
    /// on a link with no fragment, or with one where the target
    /// [replaces](Target::replacing_fragments) it.
    fn carries_marker(&self, link: Option<&str>) -> bool {
        match (&self.way, self.vendor) {
            (Way::Api { .. }, Vendor::Slack | Vendor::Matrix) => true,
            (Way::Api { .. }, Vendor::Discord) | (Way::Server { .. }, Vendor::Mastodon) => {
                link.is_some_and(|link| self.replacing || !link.contains('#'))
            }
            _ => false,
        }
    }

    /// Whether `part` fits as the first message or a later one: its text
    /// within its bound, the fields of its vendor within theirs, and the
    /// whole message within the vendor's bound, each as the vendor counts
    /// it.
    fn fits(&self, head: &Head, part: &Text, first: bool) -> bool {
        let vendor = self.vendor;
        let measure = vendor.measure();
        let text = if first {
            self.limits.most_first().or_else(|| vendor.first())
        } else {
            self.limits.most_rest().or_else(|| vendor.rest())
        };
        let within = |most: Option<usize>, size: usize| most.is_none_or(|most| size <= most);
        if !within(text, part.size(measure)) {
            return false;
        }
        let mentioned = write::mentioned(head);
        let fields = match vendor {
            // The link and the mentions are each a section of their own,
            // held to a section's bound.
            Vendor::Slack => {
                let most = self.limits.most_rest().unwrap_or(MOST_SLACK_SECTION_CHARS);
                !first
                    || (head
                        .link
                        .as_ref()
                        .is_none_or(|(_, link)| link.size(Measure::Chars) <= most)
                        && Measure::Chars.count(&mentioned) <= most)
            }
            // The title and the description of an embed are counted
            // together, and the mentions are the message's content.
            Vendor::Discord => {
                let most = self
                    .limits
                    .most_rest()
                    .unwrap_or(MOST_DISCORD_CONTENT_CHARS);
                !first
                    || (Measure::Chars
                        .count(&head.plain)
                        .saturating_add(part.size(Measure::Chars))
                        <= MOST_DISCORD_EMBED_CHARS
                        && Measure::Chars.count(&mentioned) <= most)
            }
            Vendor::Teams | Vendor::Matrix | Vendor::Mastodon | Vendor::Ntfy | Vendor::Gotify => {
                true
            }
        };
        let message = self.limits.most_message().or_else(|| self.most_message());
        fields
            && within(message, {
                let ids = Ids::longest(self, first);
                match vendor {
                    Vendor::Mastodon => write::counted(self, head, part, first),
                    Vendor::Ntfy => write::notice(head, part, first).len(),
                    // The Bot Framework counts a message in bytes of UTF-16.
                    Vendor::Teams if self.is_teams_bot() => Measure::Utf16
                        .count(&write::body(self, head, part, first, &ids))
                        .saturating_mul(2),
                    _ => write::body(self, head, part, first, &ids).len(),
                }
            })
    }
}

/// `title` within `most` as `measure` counts it, cut between graphemes and
/// ended with `…` where it was cut; nothing where no grapheme fits beside
/// the `…`.
fn shortened(title: &str, most: usize, measure: Measure) -> Option<String> {
    if measure.count(title) <= most {
        return Some(title.to_owned());
    }
    let room = most.checked_sub(measure.count(ELLIPSIS))?;
    let mut kept = 0_usize;
    let mut end = 0_usize;
    for (at, grapheme) in title.grapheme_indices(true) {
        kept = kept.saturating_add(measure.count(grapheme));
        if kept > room {
            break;
        }
        end = at.saturating_add(grapheme.len());
    }
    let kept = title.get(..end)?.trim_end();
    (!kept.is_empty()).then(|| format!("{kept}{ELLIPSIS}"))
}

#[cfg(test)]
mod tests;
