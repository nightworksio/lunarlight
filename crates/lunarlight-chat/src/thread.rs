//! A post cut into the messages a vendor takes, each measured as it is
//! sent.

use jiff::Timestamp;
use lunarlight_crypto::{Framing, Parts};
use lunarlight_http::IdempotencyKey;
use lunarlight_lines::Measure;
use lunarlight_markdown::chat::{Message, Part, Profile, longest};

use crate::button::Button;
use crate::error::{Error, Kind};
use crate::mention::{self, Mention, Whom};
use crate::post::Post;
use crate::target::{Target, Way};
use crate::vendor::{
    MOST_DISCORD_ALLOWED_MENTIONS, MOST_DISCORD_CONTENT_CHARS, MOST_DISCORD_EMBED_CHARS,
    MOST_DISCORD_THREAD_NAME_CHARS, MOST_SLACK_SECTION_CHARS, Vendor,
};
use crate::verbatim;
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
    /// What the first message ends with after its mentions, in the
    /// vendor's markup, where the post has a footer.
    pub(crate) footer: Option<Message>,
    /// The colour, as `0xRRGGBB`.
    pub(crate) color: Option<u32>,
    /// The time of what is told.
    pub(crate) time: Option<Timestamp>,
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

/// The text of one message in the vendor's markup, its HTML where the
/// vendor reads HTML beside it, and whom the message pings.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Text {
    message: Message,
    mentions: Vec<Mention>,
}

impl Text {
    /// The text `message` is, pinging no one.
    pub(crate) fn of(message: &Message) -> Self {
        Self {
            message: message.clone(),
            mentions: Vec::new(),
        }
    }

    /// A message of no text that pings `mentions`.
    fn pinging(mentions: &[Mention]) -> Self {
        Self {
            message: Message::from_parts(String::new(), None),
            mentions: mentions.to_vec(),
        }
    }

    /// The same text, pinging `mentions`.
    fn with(self, mentions: &[Mention]) -> Self {
        Self {
            mentions: mentions.to_vec(),
            ..self
        }
    }

    /// The text, in the vendor's markup.
    pub(crate) fn body(&self) -> &str {
        self.message.body()
    }

    /// The HTML beside it, where there is one.
    pub(crate) fn html(&self) -> Option<&str> {
        self.message.html()
    }

    /// Whom the message pings, each held to its vendor.
    pub(crate) fn mentions(&self) -> &[Mention] {
        &self.mentions
    }

    /// Its length as `measure` counts it, its HTML with it.
    pub(crate) fn size(&self, measure: Measure) -> usize {
        self.message.size(measure)
    }

    /// The same text, ended with `…` to say that more was cut off: after
    /// its last character, or on a line of its own after a code block's
    /// closing fence, which no other character may follow; in the HTML
    /// inside its last paragraph, or as a paragraph of its own.
    pub(crate) fn ended(&self) -> Self {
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
        Self {
            message: Message::from_parts(body, html),
            mentions: self.mentions.clone(),
        }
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
    /// Why the text was posted as itself, where its Markdown was not read.
    pub(crate) literal: Option<lunarlight_markdown::Kind>,
}

impl Thread {
    /// The vendor it was cut for.
    #[must_use]
    pub const fn vendor(&self) -> Vendor {
        self.head.vendor
    }

    /// How many messages it is, those of mentions alone among them: one at
    /// least.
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
    /// the link aside: empty for a message of mentions alone.
    #[must_use]
    pub fn text(&self, index: usize) -> Option<&str> {
        self.parts.get(index).map(Text::body)
    }

    /// Whom message `index` pings: the first as many of the post's
    /// mentions as its vendor's room holds beside its text, each message of
    /// mentions alone after the text the next as many, neither more than
    /// the target's [`Limits`](crate::Limits) let it, and every other
    /// message no one; nothing where it has no message `index`.
    #[must_use]
    pub fn mentioned(&self, index: usize) -> &[Mention] {
        self.parts.get(index).map_or(&[], Text::mentions)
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
    /// [`MOST_DISCORD_THREAD_NAME_CHARS`], or the name it was
    /// [`named`](Self::named).
    #[must_use]
    pub fn thread_name(&self) -> Option<&str> {
        self.head.thread.as_deref()
    }

    /// Why its text was posted as itself, its markup shown, where it was
    /// cut [`lenient`](crate::Limits::lenient)ly and its Markdown was not
    /// read; nothing where the Markdown was written in the vendor's markup.
    #[must_use]
    pub const fn literal(&self) -> Option<lunarlight_markdown::Kind> {
        self.literal
    }

    /// Whether its first message carries the post's route beside its
    /// marker.
    #[must_use]
    pub fn routed(&self) -> bool {
        self.head.route.is_some()
    }

    /// Whether its first message carries the post's marker, which only a
    /// target whose vendor gives its history back writes, and a Discord
    /// webhook that is [`marking_links`](Target::marking_links).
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
    /// shows; and [`Kind::Unsupported`] for a target in
    /// [no place](Self::is_placed), which posts nowhere, or
    /// [`Kind::NoToken`] where it holds no token either.
    pub fn cut(&self, post: &Post) -> Result<Thread, Error> {
        self.cut_with(post, &self.own_profile())
    }

    /// `post` cut as [`cut`](Self::cut) cuts it, written in the vendor's
    /// markup as `profile` describes it: for a caller that writes a list's
    /// bullet, a task's marks, a rule, a heading or a mark of its own.
    ///
    /// The profile starts from the vendor's own, as
    /// [`Vendor::profile`] gives it, and changes only how the text looks.
    /// What keeps a message from mentioning anyone or leading where it does
    /// not show is the vendor's, as [`Profile::held_to`] holds it: the
    /// profile escapes text and writes links as the vendor's does, shows a
    /// link's target as it is written where the vendor's does, writes HTML
    /// beside the body where the vendor's does and only there, breaks every
    /// sigil the vendor's breaks, keeps every link the vendor's keeps as a
    /// mention as its text, and fences no code where the vendor's fences
    /// none. Its marks are written unescaped, so each is the vendor's own
    /// or one that can write no mention or link: a mark around emphasis,
    /// strong or struck text or a heading is one or two of the same `*`,
    /// `_` or `~`, and a bullet, a task's mark or a rule is made of
    /// spaces, `-`, `*`, `+`, `_`, `=`, `.`, `,`, `;`, `?`, `^`, `%` and
    /// the signs outside ASCII such a mark is drawn with (dashes,
    /// bullets, arrows, mathematical operators, box drawing, shapes,
    /// dingbats and emoji), none of them a sigil. The
    /// [`Limits`](crate::Limits) are the target's, as for `cut`: the
    /// Markdown is read within them, a piece no message holds is dealt
    /// with as they say, and the post is cut into at most as many messages
    /// as they allow, [`MOST_PARTS`](crate::MOST_PARTS) unless they say
    /// otherwise. The profile's own limits, lengths and last resort are
    /// not asked, and nothing of it is for a target that is sent a text
    /// [as it stands](Self::apprise_at).
    ///
    /// ```
    /// use lunarlight_chat::{Post, Target, Vendor};
    /// use lunarlight_secret::Secret;
    ///
    /// let target = Target::slack_webhook(Secret::new(
    ///     "https://hooks.slack.com/services/x".to_owned(),
    /// ))?;
    /// let profile = Vendor::Slack.profile().bullet("* ").rule("----");
    /// let post = Post::new("Notes", "- one\n- two\n\n---")?;
    /// let thread = target.cut_with(&post, &profile)?;
    /// assert_eq!(thread.text(0), Some("* one\n* two\n\n----"));
    /// # Ok::<(), lunarlight_chat::Error>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`Kind::BadProfile`] where the profile is not held to the vendor's,
    /// and what [`cut`](Self::cut) refuses.
    pub fn cut_with(&self, post: &Post, profile: &Profile) -> Result<Thread, Error> {
        self.tokened()?;
        let vendor = self.vendor;
        if !self.is_placed() {
            return Err(Error::of(Kind::Unsupported, vendor));
        }
        let profile = self.held_profile(profile)?;
        let mentions = mention::held(post.mentions(), vendor, self.limits.most_mentions())?;
        let buttons = self.held_buttons(post.buttons())?;
        let head = self.headed(post, &profile, buttons)?;
        let key = post.idempotency_key().cloned();
        let room = self.first_pinged(&head, &mentions);
        let rest: Vec<Mention> = mentions.iter().skip(room).cloned().collect();
        let firsts: Vec<Mention> = mentions.iter().take(room).cloned().collect();
        // One message alone keeps the room its `…` takes, and anything after
        // it, which is cut off, fits.
        let single = self.single;
        let fits = |text: &Text, part: Part| match (single, part) {
            (true, Part::First) => self.fits(&head, &text.ended().with(&firsts), true),
            (true, Part::Later) => true,
            (false, Part::First) => self.fits(&head, &text.clone().with(&firsts), true),
            (false, Part::Later) => self.fits(&head, text, false),
        };
        // Where no piece of the text fits, what the first message carries
        // beside its text may leave it no room: the error then says how
        // long that is. A piece wider than the room it is left is of the
        // text's own making, and the error names no size.
        let (cut, literal) = self
            .chunked(&profile, post.markdown(), |message, part| {
                fits(&Text::of(message), part)
            })
            .map_err(
                |error| match self.over(&head, &Text::pinging(&firsts), true) {
                    Some((size, most)) if error.reason() == Kind::TooNarrow => {
                        error.sized(size, most)
                    }
                    _ => error,
                },
            )?;
        let mut parts: Vec<Text> = cut.iter().map(Text::of).collect();
        if single {
            let more = parts.len() > 1;
            parts.truncate(1);
            if more {
                parts = parts.iter().map(Text::ended).collect();
            }
        }
        // One message pings no more than the limits let its first, nor
        // than its room holds.
        if single {
            if let Some((count, most)) = past(mentions.len(), self.limits.most_first_mentions()) {
                return Err(Error::of(Kind::TooManyMentions, vendor).sized(count, most));
            }
            if let Some((size, most)) = self.over(&head, &Text::pinging(&mentions), true) {
                return Err(narrow(vendor, size, most));
            }
        }
        if let Some(first) = parts.first_mut() {
            *first = first.clone().with(&firsts);
        }
        parts.extend(self.pinged(&head, &rest)?);
        // A text of nothing is one part the cut never measures, so each part
        // is held to its bounds once more, as it is sent, its mentions with
        // it.
        let unfit = parts
            .iter()
            .enumerate()
            .find_map(|(index, part)| self.over(&head, part, index == 0));
        if let Some((size, most)) = unfit {
            return Err(narrow(vendor, size, most));
        }
        let most = self.limits.most_parts();
        if parts.len() > most {
            return Err(Error::of(Kind::TooManyParts, vendor).sized(parts.len(), most));
        }
        Ok(Thread {
            head,
            parts,
            key,
            literal,
        })
    }

    /// What the messages of `post` share, written with `profile`: its
    /// title, shortened to its limit, the name of the thread a forum post
    /// opens, its link, with its marker where the link carries it, its
    /// footer, and `buttons`, which are held to the target already.
    ///
    /// # Errors
    ///
    /// [`Kind::TooNarrow`], with how long the title is and how long it may
    /// be, where no grapheme of it fits beside its `…`; [`Kind::Markdown`]
    /// where the link or the footer is not written.
    fn headed(
        &self,
        post: &Post,
        profile: &Profile<'_>,
        buttons: Vec<Button>,
    ) -> Result<Head, Error> {
        let vendor = self.vendor;
        let most = self.limits.most_title().unwrap_or_else(|| vendor.title());
        let plain = shortened(post.title(), most, vendor.measure())
            .ok_or_else(|| narrow(vendor, vendor.measure().count(post.title()), most))?;
        // A forum post opens a thread named by its title, which Discord
        // holds to fewer characters than an embed's title.
        let thread = self
            .forum
            .then(|| {
                let most = MOST_DISCORD_THREAD_NAME_CHARS;
                shortened(&plain, most, Measure::Chars)
                    .ok_or_else(|| narrow(vendor, Measure::Chars.count(&plain), most))
            })
            .transpose()?;
        let marker = post
            .marked_as()
            .filter(|_| self.carries_marker(post.link_url()));
        let route = post.routed_as().filter(|_| marker.is_some());
        let link = post
            .link_url()
            .map(|url| {
                // Discord, Mastodon and ntfy carry the marker on the link alone,
                // in place of its own fragment where the target says so.
                let url = match (marker, vendor) {
                    (Some(marker), Vendor::Discord | Vendor::Mastodon | Vendor::Ntfy) => {
                        let page = url.split_once('#').map_or(url, |(page, _)| page);
                        let routed = route.map(|route| format!("{route}.")).unwrap_or_default();
                        format!("{page}#{}-{routed}{marker}", self.marking)
                    }
                    // One that carries none claims none either.
                    _ => self.unclaimed(url).into_owned(),
                };
                let shown = if self.verbatim() {
                    url.clone()
                } else {
                    format!("<{url}>")
                };
                self.converted(profile, &shown)
                    .map(|written| (url, written))
            })
            .transpose()
            .map_err(|error| Error::unreadable(&error, vendor))?;
        let footer = post
            .footer_text()
            .map(|markdown| self.converted(profile, markdown))
            .transpose()
            .map_err(|error| Error::unreadable(&error, vendor))?;
        Ok(Head {
            vendor,
            title: if self.verbatim() {
                verbatim::as_it_stands(&plain)
            } else {
                profile.literal(&plain)
            },
            plain,
            link,
            footer,
            color: post.color_value(),
            time: post.at(),
            marker: marker.map(ToOwned::to_owned),
            route: route.map(ToOwned::to_owned),
            thread,
            buttons,
        })
    }

    /// `profile` as a post is written with on this target: held to the
    /// vendor's own, as [`Profile::held_to`] holds it, in all that keeps a
    /// message from mentioning anyone or leading where it does not show,
    /// and reading the Markdown within the target's limits, a piece no
    /// message holds dealt with as they say.
    ///
    /// # Errors
    ///
    /// [`Kind::BadProfile`] where it is not held to the vendor's profile.
    fn held_profile<'p>(&self, profile: &Profile<'p>) -> Result<Profile<'p>, Error> {
        let own = self.own_profile();
        profile
            .held_to(&own)
            .map_err(|_| Error::of(Kind::BadProfile, self.vendor))?;
        Ok(profile
            .limits(self.limits.markdown_limits())
            .last_resort(own.cuts()))
    }

    /// `markdown` cut by `profile` into the parts `fits` holds for, and,
    /// where the limits are [`lenient`](crate::Limits::lenient) and the
    /// Markdown was not read, why the text was cut as itself: a post's
    /// text and an answer are cut alike.
    ///
    /// # Errors
    ///
    /// As [`cut`](Self::cut), for the text, where the limits are not
    /// lenient, and for a text sent as it stands, [`Kind::TooNarrow`]
    /// alone.
    pub(crate) fn chunked(
        &self,
        profile: &Profile,
        markdown: &str,
        fits: impl Fn(&Message, Part) -> bool,
    ) -> Result<(Vec<Message>, Option<lunarlight_markdown::Kind>), Error> {
        if self.verbatim() {
            return Ok((verbatim::cut(markdown, self.vendor, fits)?, None));
        }
        if self.limits.is_lenient() {
            let written = profile.chunk_fitting_or_literal(markdown, fits);
            let literal = written.refused().map(lunarlight_markdown::Error::reason);
            return Ok((written.into_written(), literal));
        }
        let cut = profile
            .chunk_fitting(markdown, fits)
            .map_err(|error| Error::unreadable(&error, self.vendor))?;
        Ok((cut, None))
    }

    /// How many of `mentions`, from the first, the first message pings: as
    /// many as its room holds beside a text, which is cut to fit beside
    /// them, and no more than the limits let it.
    fn first_pinged(&self, head: &Head, mentions: &[Mention]) -> usize {
        together(mentions, self.limits.most_first_mentions(), &|text| {
            self.fits(head, text, true)
        })
    }

    /// The messages of mentions alone that ping `rest` after the text, each
    /// as many as its room holds and the limits let it, in order.
    ///
    /// # Errors
    ///
    /// [`Kind::TooNarrow`] where a mention does not fit a message of its
    /// own; [`Kind::TooManyMentions`], with how many are left to ping,
    /// where the limits let such a message ping none.
    fn pinged(&self, head: &Head, rest: &[Mention]) -> Result<Vec<Text>, Error> {
        let most = self.limits.most_rest_mentions();
        if most == Some(0) && !rest.is_empty() {
            return Err(Error::of(Kind::TooManyMentions, self.vendor).sized(rest.len(), 0));
        }
        let over = |text: &Text| self.over(head, text, false);
        grouped(rest, most, &over).map_err(|(size, most)| narrow(self.vendor, size, most))
    }

    /// Whether a post that leads to `link` carries its marker to this
    /// target where it reads it back: Slack's Web API in a message's
    /// metadata, Matrix in an event's content, Gotify in a notice's
    /// extras, a Discord bot, Mastodon and
    /// ntfy on a link with no fragment, or with one where the target
    /// [replaces](Target::replacing_fragments) it, and a Discord webhook
    /// on such a link where it is [`marking_links`](Target::marking_links).
    /// A plain webhook is told the marker as it is, for whoever reads it.
    /// A Gotify notice carries it whether or not the target holds the
    /// client token that reads it back, as what posts need not read.
    fn carries_marker(&self, link: Option<&str>) -> bool {
        let on_link = || link.is_some_and(|link| self.replacing || !link.contains('#'));
        match (&self.way, self.vendor) {
            (Way::Api { .. }, Vendor::Slack | Vendor::Matrix)
            | (Way::Server { .. }, Vendor::Gotify)
            | (Way::Webhook { .. }, Vendor::Webhook) => true,
            (Way::Api { .. }, Vendor::Discord)
            | (Way::Server { .. }, Vendor::Mastodon)
            | (Way::Topic { .. }, Vendor::Ntfy) => on_link(),
            (Way::Webhook { .. }, Vendor::Discord) => self.marks_links() && on_link(),
            _ => false,
        }
    }

    /// Whether `part` fits as the first message or a later one: within
    /// every bound [`over`](Self::over) holds it to.
    fn fits(&self, head: &Head, part: &Text, first: bool) -> bool {
        self.over(head, part, first).is_none()
    }

    /// The first bound `part` passes as the first message or a later one,
    /// as how long what is held to it is and how long it may be: its text
    /// within its bound, the fields of its vendor within theirs, and the
    /// whole message within the vendor's bound, each as the vendor counts
    /// it; nothing where it fits.
    fn over(&self, head: &Head, part: &Text, first: bool) -> Option<(usize, usize)> {
        self.passed(head, part, first, &|| self.whole(head, part, first))
    }

    /// How long the whole message of `part` is, as the first message or a
    /// later one, as it is sent and as the vendor counts it.
    fn whole(&self, head: &Head, part: &Text, first: bool) -> usize {
        let ids = Ids::longest(self, first);
        match self.vendor {
            Vendor::Mastodon => write::counted(self, head, part, first),
            Vendor::Ntfy => write::notice(head, part, first).len(),
            // The Bot Framework counts a message in bytes of UTF-16.
            Vendor::Teams if self.is_teams_bot() => Measure::Utf16
                .count(&write::body(self, head, part, first, &ids))
                .saturating_mul(2),
            _ => write::body(self, head, part, first, &ids).len(),
        }
    }

    /// The first bound `part` passes, as [`over`](Self::over) says, with
    /// `whole` telling how long the whole message is. To tell it a message
    /// is written, and a cut asks this of every piece it tries, so `whole`
    /// is asked only where a bound holds the whole message and the part
    /// passes no bound before it.
    fn passed(
        &self,
        head: &Head,
        part: &Text,
        first: bool,
        whole: &dyn Fn() -> usize,
    ) -> Option<(usize, usize)> {
        let vendor = self.vendor;
        let measure = vendor.measure();
        let text = if first {
            self.limits.most_first().or_else(|| vendor.first())
        } else {
            self.limits.most_rest().or_else(|| vendor.rest())
        };
        let mentioned = write::mentioned(vendor, part.mentions());
        let fields =
            || match vendor {
                // The link, the mentions and the footer are each a section of
                // their own, held to a section's bound.
                Vendor::Slack => {
                    let most = self.limits.most_rest().unwrap_or(MOST_SLACK_SECTION_CHARS);
                    let section = |piece: Option<&Message>| {
                        piece
                            .filter(|_| first)
                            .and_then(|piece| past(piece.size(Measure::Chars), Some(most)))
                    };
                    past(Measure::Chars.count(&mentioned), Some(most))
                        .or_else(|| section(head.link.as_ref().map(|(_, link)| link)))
                        .or_else(|| section(head.footer.as_ref()))
                }
                // The title and the description of an embed are counted
                // together, and the mentions are the message's content, each
                // message pinging at most as many users and roles as Discord
                // lets it.
                Vendor::Discord => {
                    let most = self
                        .limits
                        .most_rest()
                        .unwrap_or(MOST_DISCORD_CONTENT_CHARS);
                    let (users, roles) = part.mentions().iter().fold(
                        (0_usize, 0_usize),
                        |(users, roles), mention| match mention.whom() {
                            Whom::User => (users.saturating_add(1), roles),
                            Whom::Role => (users, roles.saturating_add(1)),
                        },
                    );
                    // The first message's content is its mentions and its
                    // footer.
                    let content = if first {
                        write::parted(&[&mentioned, write::footer(head, first)], write::BREAK)
                    } else {
                        mentioned.clone()
                    };
                    let embed = Measure::Chars
                        .count(&head.plain)
                        .saturating_add(part.size(Measure::Chars));
                    past(Measure::Chars.count(&content), Some(most))
                        .or_else(|| past(users, Some(MOST_DISCORD_ALLOWED_MENTIONS)))
                        .or_else(|| past(roles, Some(MOST_DISCORD_ALLOWED_MENTIONS)))
                        .or_else(|| past(embed, Some(MOST_DISCORD_EMBED_CHARS)).filter(|_| first))
                }
                Vendor::Teams
                | Vendor::Matrix
                | Vendor::Mastodon
                | Vendor::Ntfy
                | Vendor::Gotify
                | Vendor::Apprise
                | Vendor::Webhook => None,
            };
        let message = self.limits.most_message().or_else(|| self.most_message());
        past(part.size(measure), text)
            .or_else(fields)
            .or_else(|| message.and_then(|most| past(whole(), Some(most))))
    }
}

/// How many of `mentions`, from the first, one message pings: as many as
/// `fits` holds for a message of them alone, and no more than `most`. A
/// mention more never makes a message shorter, so the count is searched
/// for, and the messages written to find it name about as many people for
/// each step of the search as the message found.
fn together(mentions: &[Mention], most: Option<usize>, fits: &dyn Fn(&Text) -> bool) -> usize {
    let available = most.map_or(mentions.len(), |most| most.min(mentions.len()));
    longest(available, &|count| {
        fits(&Text::pinging(mentions.get(..count).unwrap_or_default()))
    })
}

/// `mentions` in messages of mentions alone, in order, each pinging as many
/// as pass no bound `over` holds a message to and no more than `most`,
/// which is one at least.
///
/// # Errors
///
/// How long the message of a mention alone is and how long it may be, as
/// `over` says, for the first mention that fits no message of its own.
fn grouped(
    mentions: &[Mention],
    most: Option<usize>,
    over: &dyn Fn(&Text) -> Option<(usize, usize)>,
) -> Result<Vec<Text>, (usize, usize)> {
    let mut messages = Vec::new();
    let mut left = mentions;
    while let Some(mention) = left.first() {
        if let Some(passed) = over(&Text::pinging(std::slice::from_ref(mention))) {
            return Err(passed);
        }
        // The mention fits alone, so the group is never empty; the least is
        // said again so that each step takes one from what is left.
        let count = together(left, most, &|text| over(text).is_none()).max(1);
        let (group, after) = left.split_at_checked(count).unwrap_or((left, &[]));
        messages.push(Text::pinging(group));
        left = after;
    }
    Ok(messages)
}

/// The refusal of what is `size` long and may be `most`, each as `vendor`
/// counts it.
pub(crate) fn narrow(vendor: Vendor, size: usize, most: usize) -> Error {
    Error::of(Kind::TooNarrow, vendor).sized(size, most)
}

/// `size` and `most`, where `size` is past it: how long what does not fit
/// is and how long it may be; nothing where it fits, or where nothing
/// bounds it.
pub(crate) fn past(size: usize, most: Option<usize>) -> Option<(usize, usize)> {
    most.filter(|&most| size > most).map(|most| (size, most))
}

/// `title` within `most` as `measure` counts it, cut between graphemes and
/// ended with `…` where it was cut; nothing where no grapheme fits beside
/// the `…`.
fn shortened(title: &str, most: usize, measure: Measure) -> Option<String> {
    measure
        .shortened(title, most, ELLIPSIS)
        .map(std::borrow::Cow::into_owned)
}

#[cfg(test)]
mod tests;
