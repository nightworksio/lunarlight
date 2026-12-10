//! A post cut into the messages a vendor takes, each measured as it is
//! sent.

use jiff::Timestamp;
use lunarlight_crypto::{Framing, Parts};
use lunarlight_http::IdempotencyKey;
use lunarlight_markdown::chat::{Measure, Message, Part};
use unicode_segmentation::UnicodeSegmentation;

use crate::error::{Error, Kind};
use crate::post::Post;
use crate::target::Target;
use crate::vendor::{MOST_DISCORD_EMBED_CHARS, MOST_SLACK_SECTION_CHARS, Vendor};
use crate::write::{self, Ids};

/// What a title that is cut short ends with.
const ELLIPSIS: &str = "\u{2026}";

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
    pub(crate) parts: Vec<Message>,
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
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    /// The text of message `index` in the vendor's markup, the title and
    /// the link aside.
    #[must_use]
    pub fn text(&self, index: usize) -> Option<&str> {
        self.parts.get(index).map(Message::body)
    }

    /// The title, shortened where it was longer than its limit, as it
    /// reads.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.head.plain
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
    /// message carries the title and the link beside its text.
    ///
    /// # Errors
    ///
    /// [`Kind::Markdown`] where the Markdown is not read, as
    /// [`Error::markdown`] says; [`Kind::TooNarrow`] where the title cannot
    /// keep a grapheme beside its `…`, or a piece that is never cut, the
    /// title, the link or a grapheme of the text, does not fit a message;
    /// [`Kind::TooManyParts`] where the text takes more messages than the
    /// limits allow.
    pub fn cut(&self, post: &Post) -> Result<Thread, Error> {
        let vendor = self.vendor;
        let profile = vendor.profile().limits(self.limits.markdown_limits());
        let most = self.limits.most_title().unwrap_or_else(|| vendor.title());
        let plain = shortened(post.title(), most, vendor.measure())
            .ok_or_else(|| Error::of(Kind::TooNarrow, vendor))?;
        let link = post
            .link_url()
            .map(|url| {
                profile
                    .convert(&format!("<{url}>"))
                    .map(|written| (url.to_owned(), written))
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
        };
        let key = post.idempotency_key().cloned();
        let fits = |message: &Message, part: Part| self.fits(&head, message, part == Part::First);
        let parts = profile
            .chunk_fitting(post.markdown(), fits)
            .map_err(|error| Error::unreadable(&error, vendor))?;
        // A text of nothing is one part the cut never measures, so each part
        // is held to its bounds once more, as it is sent.
        let measured = parts.iter().enumerate().all(|(index, part)| {
            let part_of = if index == 0 { Part::First } else { Part::Later };
            fits(part, part_of)
        });
        if !measured {
            return Err(Error::of(Kind::TooNarrow, vendor));
        }
        let most = self.limits.most_parts();
        if parts.len() > most {
            return Err(Error::of(Kind::TooManyParts, vendor).sized(parts.len(), most));
        }
        Ok(Thread { head, parts, key })
    }

    /// Whether `part` fits as the first message or a later one: its text
    /// within its bound, the fields of its vendor within theirs, and the
    /// whole message within the vendor's bound, each as the vendor counts
    /// it.
    fn fits(&self, head: &Head, part: &Message, first: bool) -> bool {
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
        let fields = match vendor {
            // The link is a section of its own, held to a section's bound.
            Vendor::Slack => {
                !first
                    || head.link.as_ref().is_none_or(|(_, link)| {
                        let most = self.limits.most_rest().unwrap_or(MOST_SLACK_SECTION_CHARS);
                        link.size(Measure::Chars) <= most
                    })
            }
            // The title and the description of an embed are counted
            // together.
            Vendor::Discord => {
                !first
                    || Measure::Chars
                        .count(&head.plain)
                        .saturating_add(part.size(Measure::Chars))
                        <= MOST_DISCORD_EMBED_CHARS
            }
            Vendor::Teams | Vendor::Matrix | Vendor::Mastodon => true,
        };
        let message = self.limits.most_message().or_else(|| vendor.message());
        fields
            && within(message, {
                let ids = Ids::longest(self, first);
                match vendor {
                    Vendor::Mastodon => write::counted(self, head, part, first),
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
