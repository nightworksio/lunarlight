//! What is said: a title, a text in Markdown, and where it leads.

use jiff::Timestamp;
use lunarlight_http::IdempotencyKey;

use crate::button::Button;
use crate::error::{Error, Kind};
use crate::mention::Mention;

/// The schemes a post's link may have: the web's, in lower case, as
/// `lunarlight_markdown::chat` keeps a link to them as one.
const SCHEMES: [&str; 2] = ["https://", "http://"];

/// A post: its title, its text in Markdown, and what a vendor shows beside
/// them where it shows it.
///
/// The title is one line of plain text: nothing in it is read as markup, a
/// mention or a link on any vendor. The text is Markdown, which each vendor
/// is written in its own markup, and which mentions no one and leads
/// nowhere it does not show, whoever wrote it.
///
/// ```
/// use lunarlight_chat::Post;
///
/// let post = Post::new("Release 2.0\nis out", "Read **all** about it.")?
///     .link("https://example.org/releases/2.0")?;
/// assert_eq!(post.title(), "Release 2.0 is out");
/// # Ok::<(), lunarlight_chat::Error>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    title: String,
    markdown: String,
    link: Option<String>,
    color: Option<u32>,
    time: Option<Timestamp>,
    key: Option<IdempotencyKey>,
    mentions: Vec<Mention>,
    marker: Option<String>,
    route: Option<String>,
    buttons: Vec<Button>,
    footer: Option<String>,
}

impl Post {
    /// The post titled `title`, saying `markdown`.
    ///
    /// The title is folded onto one line: every run of white space, a line
    /// end among them, is one space, and none is kept at either end.
    ///
    /// # Errors
    ///
    /// [`Kind::NoTitle`] where the title is nothing but white space: every
    /// vendor shows a post by its title, and Slack and Discord refuse an
    /// empty one.
    pub fn new(title: &str, markdown: &str) -> Result<Self, Error> {
        let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
        if title.is_empty() {
            return Err(Error::new(Kind::NoTitle));
        }
        Ok(Self {
            title,
            markdown: markdown.to_owned(),
            link: None,
            color: None,
            time: None,
            key: None,
            mentions: Vec::new(),
            marker: None,
            route: None,
            buttons: Vec::new(),
            footer: None,
        })
    }

    /// The same post, leading to `url`: written after its text, and on
    /// Discord as its embed's link.
    ///
    /// # Errors
    ///
    /// [`Kind::BadLink`] where `url` is not `https://` or `http://`, in
    /// lower case, followed by printable ASCII with no `<` or `>`: a link
    /// beyond ASCII is written percent-encoded, as a URL parser writes it,
    /// and an angle bracket would end the link in the markup that writes
    /// it.
    pub fn link(self, url: &str) -> Result<Self, Error> {
        if !web(url) {
            return Err(Error::new(Kind::BadLink));
        }
        Ok(Self {
            link: Some(url.to_owned()),
            ..self
        })
    }

    /// The same post, coloured `red`, `green` and `blue` where the vendor
    /// colours a post: Discord, along its embed.
    #[must_use]
    pub fn color(self, red: u8, green: u8, blue: u8) -> Self {
        Self {
            color: Some(u32::from_be_bytes([0, red, green, blue])),
            ..self
        }
    }

    /// The same post, of what happened `at`, where the vendor shows a
    /// post's time: Discord, in its embed's footer.
    #[must_use]
    pub fn time(self, at: Timestamp) -> Self {
        Self {
            time: Some(at),
            ..self
        }
    }

    /// The same post, taken once by a vendor that is sent it twice under
    /// `key`: a Matrix room by each message's transaction id, which it
    /// needs, Mastodon by each status's `Idempotency-Key`, and Discord, for
    /// a bot, by each message's nonce. Each message of the thread is sent
    /// under a key of its own, drawn from `key` and its place.
    ///
    /// A key names one attempt to post: the same post sent again because
    /// its answer was lost is sent under the same key, and a second post of
    /// the same words under a new one.
    #[must_use]
    pub fn key(self, key: &IdempotencyKey) -> Self {
        Self {
            key: Some(key.clone()),
            ..self
        }
    }

    /// The same post, mentioning `mention`: pinging the person or the group
    /// it names, as its vendor writes a mention, in its first message where
    /// that message's room holds it, and in a message of mentions alone
    /// after the text where not. Nobody is mentioned that the post does not
    /// name here, whatever its title and its text say. Each is held to the
    /// vendor's shape when the post is cut, and named once however often it
    /// is given.
    #[must_use]
    pub fn mention(mut self, mention: Mention) -> Self {
        self.mentions.push(mention);
        self
    }

    /// The same post, its first message carrying `button` after those
    /// given before it, where the vendor shows buttons: Slack in an
    /// `actions` block, Discord in rows of five, Teams as its card's
    /// actions. A post carrying one to a vendor that shows none is refused
    /// when it is cut, rather than posted without it; see
    /// [`Vendor::shows_buttons`](crate::Vendor::shows_buttons).
    #[must_use]
    pub fn button(mut self, button: Button) -> Self {
        self.buttons.push(button);
        self
    }

    /// The buttons its first message carries, in the order they were given.
    #[must_use]
    pub fn buttons(&self) -> &[Button] {
        &self.buttons
    }

    /// The same post, its first message ending with `markdown` after its
    /// mentions, and on Mastodon before its link: a line such as how to
    /// answer it, written in the vendor's markup as the text is, and pinging
    /// no one. It is never cut: a
    /// footer its first message has no room for is refused when the post
    /// is cut.
    #[must_use]
    pub fn footer(self, markdown: &str) -> Self {
        Self {
            footer: Some(markdown.to_owned()),
            ..self
        }
    }

    /// The Markdown its first message ends with, where it has a footer.
    #[must_use]
    pub fn footer_text(&self) -> Option<&str> {
        self.footer.as_deref()
    }

    /// The same post, carrying `marker` where the target can read it back
    /// from the channel's history, so that the post is found again: in a
    /// Slack message's metadata, in a Matrix event's content, in a Gotify
    /// notice's extras, and on a
    /// Discord bot's, a Mastodon or an ntfy post's link as its fragment,
    /// where it has a link that has none. A plain webhook is sent it as it
    /// is. A Discord webhook writes it so where it
    /// is [`marking_links`](crate::Target::marking_links).
    /// [`Thread::marked`](crate::Thread::marked) says whether it was
    /// written.
    ///
    /// # Errors
    ///
    /// [`Kind::BadMarker`] where `marker` is not 1 to
    /// [`MOST_MARKER_BYTES`](crate::MOST_MARKER_BYTES) lower-case ASCII
    /// letters, digits, `-` and `_`, which each of those places holds as it
    /// is written.
    pub fn marker(self, marker: &str) -> Result<Self, Error> {
        if !crate::history::marker_value(marker) {
            return Err(Error::new(Kind::BadMarker));
        }
        Ok(Self {
            marker: Some(marker.to_owned()),
            ..self
        })
    }

    /// The same post, carrying `route` beside its marker: a second mark
    /// that names where the post went, so that an application that posts
    /// one thing along several routes to one channel tells its posts apart
    /// when it reads them back. It is written only where the marker is: in
    /// a Slack message's metadata and a Gotify notice's extras as `route`,
    /// in a Matrix event's content
    /// as the marking and `.route`, and in a link's fragment between the
    /// marking and the marker, `{marking}-{route}.{marker}`.
    ///
    /// # Errors
    ///
    /// [`Kind::BadMarker`] where `route` is not written as a
    /// [`marker`](Self::marker) is.
    pub fn route(self, route: &str) -> Result<Self, Error> {
        if !crate::history::marker_value(route) {
            return Err(Error::new(Kind::BadMarker));
        }
        Ok(Self {
            route: Some(route.to_owned()),
            ..self
        })
    }

    /// The route it carries beside its marker, where it has one.
    #[must_use]
    pub fn routed_as(&self) -> Option<&str> {
        self.route.as_deref()
    }

    /// The marker it carries, where it has one.
    #[must_use]
    pub fn marked_as(&self) -> Option<&str> {
        self.marker.as_deref()
    }

    /// The title, on one line.
    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The text, in Markdown.
    #[must_use]
    pub fn markdown(&self) -> &str {
        &self.markdown
    }

    /// Where it leads, where it leads anywhere.
    #[must_use]
    pub fn link_url(&self) -> Option<&str> {
        self.link.as_deref()
    }

    /// Its colour, as `0xRRGGBB`, where it has one.
    #[must_use]
    pub const fn color_value(&self) -> Option<u32> {
        self.color
    }

    /// When what it tells of happened, where it says.
    #[must_use]
    pub const fn at(&self) -> Option<Timestamp> {
        self.time
    }

    /// Whom it mentions, in the order they were named.
    #[must_use]
    pub fn mentions(&self) -> &[Mention] {
        &self.mentions
    }

    /// The key it is sent under, where it has one.
    #[must_use]
    pub const fn idempotency_key(&self) -> Option<&IdempotencyKey> {
        self.key.as_ref()
    }
}

/// Whether `url` is a web address written as one: `https://` or
/// `http://`, in lower case, and more, all of it printable ASCII but `<`
/// and `>`.
pub(crate) fn web(url: &str) -> bool {
    let scheme = SCHEMES
        .iter()
        .any(|scheme| url.len() > scheme.len() && url.starts_with(scheme));
    scheme
        && url
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b'<' && byte != b'>')
}

#[cfg(test)]
mod tests;
