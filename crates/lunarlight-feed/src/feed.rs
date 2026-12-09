//! What a feed says, whatever format it is written in.

use std::fmt;

use jiff::Timestamp;

use crate::link::{Resolved, Written};

/// The format a feed is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Format {
    /// RSS 2.0, and the 0.9x versions before it: its items are in its
    /// `channel`.
    Rss,
    /// RSS 1.0, which is RDF: its items stand beside its `channel`.
    Rdf,
    /// Atom 1.0, RFC 4287.
    Atom,
    /// JSON Feed, 1.0 or 1.1.
    Json,
}

impl Format {
    /// The format's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Rss => "rss",
            Self::Rdf => "rdf",
            Self::Atom => "atom",
            Self::Json => "json",
        }
    }
}

/// What a text of a feed is written in, as the feed declares it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Markup {
    /// Plain text: a `<` in it is a `<`, and it shows as it is.
    Plain,
    /// HTML, as RSS writes a description and Atom a text of type `html`: a
    /// `<` in it starts a tag. Where a feed writes HTML's tags as elements
    /// rather than escaped, they are given as written.
    Html,
    /// XHTML, as Atom writes a text of type `xhtml`: markup that is XML,
    /// given as written inside the `div` that wraps it, with the references
    /// in it as they are written.
    Xhtml,
}

impl Markup {
    /// The markup's name, in `snake_case`, as a vector writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Html => "html",
            Self::Xhtml => "xhtml",
        }
    }
}

/// A text of a feed, and what it is written in.
///
/// It is given as the feed gives it, with its markup declared: what a
/// caller shows it as, and how it turns HTML into something else, are the
/// caller's. Spaces, tabs and line ends at its start and end are left out,
/// and a text with nothing else is no text.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct Text {
    pub(crate) markup: Markup,
    pub(crate) value: String,
}

impl Text {
    /// What it is written in.
    #[must_use]
    pub const fn markup(&self) -> Markup {
        self.markup
    }

    /// What it says, in its markup.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.value
    }

    /// `value`, written in `markup`, trimmed, or `None` when nothing is left.
    /// A title is one line, so a plain one has every run of space in it made
    /// one space. Space is what XML reads as space: a no-break space, which
    /// `&nbsp;` writes, keeps the words beside it together, and is kept.
    pub(crate) fn of(markup: Markup, value: &str, title: bool) -> Option<Self> {
        let value = if title && markup == Markup::Plain {
            value.split_ascii_whitespace().collect::<Vec<_>>().join(" ")
        } else {
            value.trim_ascii().to_owned()
        };
        (!value.is_empty()).then_some(Self { markup, value })
    }
}

impl fmt::Debug for Text {
    /// Its markup and how long it is, and not what it says.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Text")
            .field("markup", &self.markup)
            .field("bytes", &self.value.len())
            .finish()
    }
}

/// One entry of a feed: an RSS item, an Atom entry, a JSON Feed item.
///
/// Every field may be missing, since every format leaves some out and
/// feeds leave out more. A field written empty, or with a value that cannot
/// be read, such as a date in no format a feed writes, is missing too. Where
/// a field is written twice, the first is read.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct Entry {
    pub(crate) id: Option<String>,
    pub(crate) link: Option<String>,
    pub(crate) title: Option<Text>,
    pub(crate) summary: Option<Text>,
    pub(crate) content: Option<Text>,
    pub(crate) published: Option<Timestamp>,
    pub(crate) updated: Option<Timestamp>,
}

impl Entry {
    /// Its identifier, as written: an RSS `guid`, an RSS 1.0 item's
    /// `rdf:about`, an Atom `id`, a JSON Feed `id`, a number of which reads
    /// as it is written.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// The address of the page it stands for: an RSS `link`, the Atom
    /// `link` that is `alternate`, a JSON Feed `url`. A relative link is
    /// read against its base, and only one that is then a whole `http` or
    /// `https` URL is given, as the URL parser of every browser writes it:
    /// a link of another scheme, such as `javascript:`, is no link a reader
    /// should open.
    #[must_use]
    pub fn link(&self) -> Option<&str> {
        self.link.as_deref()
    }

    /// Its title. RSS's is plain text, Atom's is of the type it declares.
    #[must_use]
    pub const fn title(&self) -> Option<&Text> {
        self.title.as_ref()
    }

    /// What it is about, in short: an RSS `description`, an Atom
    /// `summary`, a JSON Feed `summary`.
    #[must_use]
    pub const fn summary(&self) -> Option<&Text> {
        self.summary.as_ref()
    }

    /// What it says in full: RSS's `content:encoded`, an Atom `content`
    /// held in the feed, a JSON Feed's `content_html`, or its
    /// `content_text` where it has no HTML. An Atom `content` of another
    /// media type, such as an image in base64, is no text, and is left out.
    #[must_use]
    pub const fn content(&self) -> Option<&Text> {
        self.content.as_ref()
    }

    /// When it was first published: RSS's `pubDate` or Dublin Core's
    /// `dc:date`, Atom's `published`, JSON Feed's `date_published`.
    #[must_use]
    pub const fn published(&self) -> Option<Timestamp> {
        self.published
    }

    /// When it was last changed: Atom's `updated`, JSON Feed's
    /// `date_modified`. RSS has none.
    #[must_use]
    pub const fn updated(&self) -> Option<Timestamp> {
        self.updated
    }

    /// What it says, the fullest text it has: its content, or else its
    /// summary.
    #[must_use]
    pub fn body(&self) -> Option<&Text> {
        self.content.as_ref().or(self.summary.as_ref())
    }

    /// When it is from: when it was published, or else when it was
    /// changed. An entry with neither is from when the feed was fetched, as
    /// far as a reader can tell, and that time is the caller's.
    #[must_use]
    pub fn time(&self) -> Option<Timestamp> {
        self.published.or(self.updated)
    }

    /// What tells it apart from the feed's other entries, from one read of
    /// the feed to the next: its identifier, or else its link. An entry
    /// with neither is known only by what it says, and how to tell it
    /// apart, by its title and its time for one, is the caller's.
    #[must_use]
    pub fn identity(&self) -> Option<&str> {
        self.id().or_else(|| self.link())
    }
}

impl fmt::Debug for Entry {
    /// Its texts as they print and its times, and not its identifier or its
    /// link: a private feed's links carry its credential, and its
    /// identifiers are its links as often as not.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry")
            .field("title", &self.title)
            .field("summary", &self.summary)
            .field("content", &self.content)
            .field("published", &self.published)
            .field("updated", &self.updated)
            .finish_non_exhaustive()
    }
}

/// A feed read: its format, its own title and link, and its entries in the
/// order it writes them.
#[derive(Clone, PartialEq, Eq)]
pub struct Feed {
    pub(crate) format: Format,
    pub(crate) title: Option<Text>,
    pub(crate) link: Option<String>,
    pub(crate) entries: Vec<Entry>,
}

impl Feed {
    /// The format it is written in.
    #[must_use]
    pub const fn format(&self) -> Format {
        self.format
    }

    /// Its title.
    #[must_use]
    pub const fn title(&self) -> Option<&Text> {
        self.title.as_ref()
    }

    /// The address of the site it is the feed of: an RSS `channel`'s
    /// `link`, the Atom `feed`'s `alternate` link, JSON Feed's
    /// `home_page_url`. It is read as an entry's [link](Entry::link) is.
    #[must_use]
    pub fn link(&self) -> Option<&str> {
        self.link.as_deref()
    }

    /// Its entries, in the order it writes them, which is the newest first
    /// in most feeds and not in all.
    #[must_use]
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Its entries, without the rest.
    #[must_use]
    pub fn into_entries(self) -> Vec<Entry> {
        self.entries
    }
}

impl fmt::Debug for Feed {
    /// Its format, its title as that prints and how many entries it has,
    /// and not its link, which carries a private feed's credential.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Feed")
            .field("format", &self.format)
            .field("title", &self.title)
            .field("entries", &self.entries.len())
            .finish_non_exhaustive()
    }
}

/// An entry being read, whose link is not yet made whole.
#[derive(Debug, Default)]
pub(crate) struct Draft {
    pub(crate) entry: Entry,
    pub(crate) link: Option<Written>,
}

impl Draft {
    /// The entry, with its link made whole by `resolved`.
    pub(crate) fn finish(self, resolved: &Resolved) -> Entry {
        Entry {
            link: self.link.and_then(|link| resolved.link(&link)),
            ..self.entry
        }
    }
}

/// `value` in `slot`, unless the slot holds one already: of a field written
/// twice, the first is read.
pub(crate) fn first<T>(slot: &mut Option<T>, value: Option<T>) {
    if slot.is_none() {
        *slot = value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    #[test]
    fn a_text_is_trimmed_and_a_plain_title_is_one_line() {
        let text = Text::of(Markup::Html, "  <p>a\n  b</p> ", false).unwrap();
        assert_eq!(
            (text.markup(), text.as_str()),
            (Markup::Html, "<p>a\n  b</p>")
        );
        let title = Text::of(Markup::Plain, " a\n\t b  c\u{a0}d ", true).unwrap();
        assert_eq!(title.as_str(), "a b c\u{a0}d");
        let plain = Text::of(Markup::Plain, " a\n b ", false).unwrap();
        assert_eq!(plain.as_str(), "a\n b");
        let html_title = Text::of(Markup::Html, " a\n b ", true).unwrap();
        assert_eq!(html_title.as_str(), "a\n b");
        assert_eq!(Text::of(Markup::Plain, " \n ", true), None);
        assert_eq!(Text::of(Markup::Xhtml, " \n ", false), None);
        let kept = Text::of(Markup::Html, "\u{a0}x\u{a0}", false).unwrap();
        assert_eq!(kept.as_str(), "\u{a0}x\u{a0}");
    }

    #[test]
    fn each_format_and_markup_has_a_name() {
        let formats = [Format::Rss, Format::Rdf, Format::Atom, Format::Json].map(Format::name);
        assert_eq!(formats, ["rss", "rdf", "atom", "json"]);
        let markups = [Markup::Plain, Markup::Html, Markup::Xhtml].map(Markup::name);
        assert_eq!(markups, ["plain", "html", "xhtml"]);
    }

    #[test]
    fn an_entry_falls_back_from_one_field_to_the_next() {
        let summary = Text::of(Markup::Plain, "short", false);
        let content = Text::of(Markup::Html, "<p>long</p>", false);
        let full = Entry {
            id: Some("1".to_owned()),
            link: Some("https://example.org/1".to_owned()),
            title: Text::of(Markup::Plain, "One", true),
            summary: summary.clone(),
            content: content.clone(),
            published: Some(at("2026-01-02T00:00:00Z")),
            updated: Some(at("2026-01-03T00:00:00Z")),
        };
        assert_eq!(full.id(), Some("1"));
        assert_eq!(full.link(), Some("https://example.org/1"));
        assert_eq!(full.title().map(Text::as_str), Some("One"));
        assert_eq!(full.summary(), summary.as_ref());
        assert_eq!(full.content(), content.as_ref());
        assert_eq!(full.body(), content.as_ref());
        assert_eq!(full.identity(), Some("1"));
        assert_eq!(full.published(), Some(at("2026-01-02T00:00:00Z")));
        assert_eq!(full.updated(), Some(at("2026-01-03T00:00:00Z")));
        assert_eq!(full.time(), Some(at("2026-01-02T00:00:00Z")));

        let fewer = Entry {
            id: None,
            content: None,
            published: None,
            ..full.clone()
        };
        assert_eq!(fewer.body(), summary.as_ref());
        assert_eq!(fewer.identity(), Some("https://example.org/1"));
        assert_eq!(fewer.time(), Some(at("2026-01-03T00:00:00Z")));

        let bare = Entry::default();
        assert_eq!(
            (bare.body(), bare.identity(), bare.time(), bare.title()),
            (None, None, None, None)
        );
    }

    #[test]
    fn a_feed_gives_its_parts() {
        let entry = Entry {
            id: Some("a".to_owned()),
            ..Entry::default()
        };
        let feed = Feed {
            format: Format::Atom,
            title: Text::of(Markup::Plain, "Notes", true),
            link: Some("https://example.org/".to_owned()),
            entries: vec![entry.clone()],
        };
        assert_eq!(feed.format(), Format::Atom);
        assert_eq!(feed.title().map(Text::as_str), Some("Notes"));
        assert_eq!(feed.link(), Some("https://example.org/"));
        assert_eq!(feed.entries(), std::slice::from_ref(&entry));
        assert_eq!(feed.into_entries(), [entry]);
    }

    #[test]
    fn nothing_a_feed_says_is_printed() {
        let link = "https://example.org/private?token=hunter1";
        let entry = Entry {
            id: Some(link.to_owned()),
            link: Some(link.to_owned()),
            title: Text::of(Markup::Plain, "hunter2", true),
            summary: Text::of(Markup::Html, "<p>hunter3</p>", false),
            content: None,
            published: Some(at("2026-01-02T00:00:00Z")),
            updated: None,
        };
        let feed = Feed {
            format: Format::Rss,
            title: Text::of(Markup::Plain, "hunter4", true),
            link: Some(link.to_owned()),
            entries: vec![entry.clone(), Entry::default()],
        };
        let printers: [&dyn fmt::Debug; 3] = [&feed, &entry, &entry.summary];
        let printed = printers.map(|one| format!("{one:?}"));
        assert_eq!(
            printed,
            [
                "Feed { format: Rss, title: Some(Text { markup: Plain, bytes: 7 }), entries: 2, .. }",
                "Entry { title: Some(Text { markup: Plain, bytes: 7 }), \
                 summary: Some(Text { markup: Html, bytes: 14 }), content: None, \
                 published: Some(2026-01-02T00:00:00Z), updated: None, .. }",
                "Some(Text { markup: Html, bytes: 14 })",
            ]
        );
        for one in printers {
            for shown in [format!("{one:?}"), format!("{one:#?}")] {
                for secret in ["hunter", "token", "example"] {
                    assert!(!shown.contains(secret), "{shown} shows {secret}");
                }
            }
        }
    }
}
