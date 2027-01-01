//! RSS 2.0, RSS 1.0 and Atom, read from their XML.
//!
//! The feed is read an event at a time. Its root, an RSS `channel` and each
//! entry are opened as they come; every other element is read whole, as a
//! field of the part it is in or as something passed over, so nothing but
//! those parts is ever open here. Only the elements directly in a part are
//! its fields: the `id` of an Atom entry's `source`, which names the feed
//! the entry was copied from, is not the entry's.
//!
//! References to HTML's entities, which feeds write as if they were HTML,
//! say what they say in HTML, and an unknown one is kept as it is written.
//! A document type that only names its definition, as RSS 0.91 writes one,
//! is passed over, and so are white space before the declaration and `--`
//! in a comment, which XML does not allow.

mod space;

use jiff::Timestamp;
use lunarlight_xml::{Doctype, Element, Entities, Event, Node, Reader};

use crate::error::{Error, Kind, from_xml};
use crate::feed::{Draft, Entry, Feed, Format, Markup, Text, first};
use crate::link::{self, Bases, Written};
use crate::options::Options;
use crate::when::when;
use space::{Scopes, Space};

/// Reads `text`, which starts as XML, as a feed.
pub(crate) fn read(text: &str, options: &Options) -> Result<Feed, Error> {
    let xml = lunarlight_xml::Options::new(options.limits.most_depth())
        .doctype(Doctype::Named)
        .entities(Entities::Html)
        .lenient();
    let mut reader = Reader::new(text, xml);
    let root = reader
        .read_to_root(|_| {})
        .map_err(|error| unrooted(error, text))?;
    let format = match root.local() {
        "rss" => Format::Rss,
        "RDF" => Format::Rdf,
        "feed" => Format::Atom,
        _ => return Err(Error::new(Kind::NotAFeed, text, root.start_tag().start)),
    };
    let mut reading = Reading {
        text,
        atom: format == Format::Atom,
        most: options.entries,
        scopes: Scopes::default(),
        bases: Bases::default(),
        open: vec![Part::Root],
        head: Head::default(),
        drafts: Vec::new(),
        unreadable: 0,
    };
    reading.scopes.enter(&root, &mut reading.bases);
    loop {
        match reader.read() {
            Ok(Event::Start(element)) => reading.start(&mut reader, element)?,
            Ok(Event::End(_)) => reading.end(),
            Ok(Event::Eof) => break,
            Ok(
                Event::Text(_)
                | Event::CData(_)
                | Event::Comment(_)
                | Event::Instruction(_)
                | Event::Doctype(_)
                | Event::Stray(_),
            ) => {}
            Err(error) => reading.stopped(&mut reader, error)?,
        }
    }
    let Reading {
        head,
        bases,
        drafts,
        unreadable,
        ..
    } = reading;
    let base = link::document(options.address.as_ref(), head.own.as_deref());
    let resolved = bases.resolve(base);
    Ok(Feed {
        format,
        title: head.title,
        link: head.link.and_then(|link| resolved.link(&link)),
        next: head.next.and_then(|next| resolved.link(&next)),
        entries: drafts
            .into_iter()
            .map(|draft| draft.finish(&resolved))
            .collect(),
        unreadable,
    })
}

/// Why a text that starts as XML has no root element: an error of the XML
/// reader, or the text ending before an element. A text with no element is
/// no feed.
fn unrooted(error: lunarlight_xml::Error, text: &str) -> Error {
    if error.reason() == lunarlight_xml::Kind::NoRoot {
        return Error::new(Kind::NotAFeed, text, error.at());
    }
    from_xml(error, text)
}

/// A part of a feed that is open.
#[derive(Debug)]
enum Part {
    /// The root element: `rss`, `rdf:RDF` or `feed`.
    Root,
    /// An RSS `channel`.
    Channel,
    /// An item or an entry.
    Entry(Box<Draft>),
}

/// What the feed says of itself.
#[derive(Debug, Default)]
struct Head {
    title: Option<Text>,
    link: Option<Written>,
    /// Its own word for where it is: the link that is `self`.
    own: Option<String>,
    /// Its next page: the link that is `next`.
    next: Option<Written>,
}

/// A feed, part-way through being read.
struct Reading<'t> {
    text: &'t str,
    /// Whether it is Atom, rather than RSS.
    atom: bool,
    most: usize,
    scopes: Scopes,
    bases: Bases,
    open: Vec<Part>,
    head: Head,
    drafts: Vec<Draft>,
    /// How many entries nest too deep and are passed over.
    unreadable: usize,
}

/// Whose element an element is, as far as a feed of one format reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Vocabulary {
    /// RSS's own, in an RSS feed.
    Rss,
    /// Atom's: its own in an Atom feed, and borrowed in an RSS one.
    Atom,
    Dc,
    Content,
    Other,
}

impl Vocabulary {
    /// The vocabulary of an element in `space`, in a feed that is Atom or
    /// not. An Atom feed that declares no namespace is read as Atom, as
    /// careless ones are written.
    const fn of(space: Space, atom: bool) -> Self {
        match (space, atom) {
            (Space::Atom, _) | (Space::None, true) => Self::Atom,
            (Space::None | Space::Rss, false) => Self::Rss,
            (Space::Dc, _) => Self::Dc,
            (Space::Content, _) => Self::Content,
            (Space::Rss, true) | (Space::Rdf | Space::Other, _) => Self::Other,
        }
    }
}

/// A field of a feed or an entry, as an element names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Id,
    /// A text, in the markup it is written in where it does not declare
    /// one.
    Title(Markup),
    Summary(Markup),
    Content(Markup),
    /// RSS's link, whose text is the address.
    Link,
    /// Atom's link, whose `href` is the address and whose `rel` says what
    /// it leads to.
    AtomLink,
    Published,
    Updated,
}

impl Field {
    /// The field an element of `local` in `vocabulary` is, if any.
    ///
    /// RSS's title is plain text, and its `description` and the content
    /// module's `encoded` are HTML. An Atom text that declares no type is
    /// plain.
    fn of(vocabulary: Vocabulary, local: &str) -> Option<Self> {
        let field = match (vocabulary, local) {
            (Vocabulary::Rss, "guid") | (Vocabulary::Atom, "id") => Self::Id,
            (Vocabulary::Rss | Vocabulary::Atom, "title") => Self::Title(Markup::Plain),
            (Vocabulary::Rss, "description") => Self::Summary(Markup::Html),
            (Vocabulary::Atom, "summary") => Self::Summary(Markup::Plain),
            (Vocabulary::Content, "encoded") => Self::Content(Markup::Html),
            (Vocabulary::Atom, "content") => Self::Content(Markup::Plain),
            (Vocabulary::Rss, "link") => Self::Link,
            (Vocabulary::Atom, "link") => Self::AtomLink,
            (Vocabulary::Rss, "pubDate")
            | (Vocabulary::Dc, "date")
            | (Vocabulary::Atom, "published") => Self::Published,
            (Vocabulary::Atom, "updated") => Self::Updated,
            _ => return None,
        };
        Some(field)
    }
}

/// What a field says, read from its element.
#[derive(Debug)]
enum Value {
    Id(Option<String>),
    Title(Option<Text>),
    Summary(Option<Text>),
    Content(Option<Text>),
    /// A link to the page the entry or the feed stands for.
    Link(Option<Written>),
    /// A link to the feed itself.
    Own(Option<String>),
    /// A link to the feed's next page.
    Next(Option<Written>),
    Published(Option<Timestamp>),
    Updated(Option<Timestamp>),
    /// A link that leads anywhere else.
    Elsewhere,
}

impl Value {
    /// What `element`, a `field` within `scopes`, says.
    fn of(field: Field, element: &Element<'_>, text: &str, scopes: &Scopes) -> Self {
        let read = |markup, title| construct(text, scopes, element, markup, title);
        match field {
            Field::Id => Self::Id(id(&element.text())),
            Field::Title(markup) => Self::Title(read(markup, true)),
            Field::Summary(markup) => Self::Summary(read(markup, false)),
            Field::Content(markup) => Self::Content(read(markup, false)),
            Field::Link => Self::Link(Written::new(&element.text(), scopes.base())),
            Field::AtomLink => {
                let href = scopes.attribute(element, Space::None, "href");
                match rel(scopes.attribute(element, Space::None, "rel")) {
                    Rel::Alternate => {
                        Self::Link(href.and_then(|href| Written::new(href, scopes.base())))
                    }
                    Rel::Own => Self::Own(href.and_then(id)),
                    Rel::Next => {
                        Self::Next(href.and_then(|href| Written::new(href, scopes.base())))
                    }
                    Rel::Other => Self::Elsewhere,
                }
            }
            Field::Published => Self::Published(when(&element.text())),
            Field::Updated => Self::Updated(when(&element.text())),
        }
    }

    /// Kept in `draft`, unless it has the field already.
    fn into_entry(self, draft: &mut Draft) {
        let entry = &mut draft.entry;
        match self {
            Self::Id(id) => first(&mut entry.id, id),
            Self::Title(title) => first(&mut entry.title, title),
            Self::Summary(summary) => first(&mut entry.summary, summary),
            Self::Content(content) => first(&mut entry.content, content),
            Self::Link(link) => first(&mut draft.link, link),
            Self::Published(time) => first(&mut entry.published, time),
            Self::Updated(time) => first(&mut entry.updated, time),
            Self::Own(_) | Self::Next(_) | Self::Elsewhere => {}
        }
    }

    /// Kept in `head`, unless it has the field already. A feed's own
    /// summary and times are not read.
    fn into_head(self, head: &mut Head) {
        match self {
            Self::Title(title) => first(&mut head.title, title),
            Self::Link(link) => first(&mut head.link, link),
            Self::Own(own) => first(&mut head.own, own),
            Self::Next(next) => first(&mut head.next, next),
            Self::Id(_)
            | Self::Summary(_)
            | Self::Content(_)
            | Self::Published(_)
            | Self::Updated(_)
            | Self::Elsewhere => {}
        }
    }
}

/// Where an Atom link leads, as its `rel` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rel {
    /// To the page the entry or the feed stands for: `alternate`, which a
    /// link without a `rel` is.
    Alternate,
    /// To the feed itself: `self`.
    Own,
    /// To the feed's next page: `next`, as RFC 5005 pages a feed.
    Next,
    /// Anywhere else: comments, an enclosure, the page before.
    Other,
}

/// What an Atom link's `rel` says it leads to. Atom names a relation by
/// its short name or by the IANA address of it, and a relation's name is
/// read in any case (RFC 8288, section 2.1.1).
fn rel(written: Option<&str>) -> Rel {
    let Some(written) = written else {
        return Rel::Alternate;
    };
    let folded = written.trim().to_ascii_lowercase();
    let named = folded
        .strip_prefix("http://www.iana.org/assignments/relation/")
        .unwrap_or(&folded);
    match named {
        "alternate" => Rel::Alternate,
        "self" => Rel::Own,
        "next" => Rel::Next,
        _ => Rel::Other,
    }
}

impl<'t> Reading<'t> {
    /// Reads the element `element` opens: a part of the feed to open, a
    /// field to read whole, or something to pass over whole.
    fn start(&mut self, reader: &mut Reader<'t>, element: Element<'t>) -> Result<(), Error> {
        self.scopes.enter(&element, &mut self.bases);
        let vocabulary = Vocabulary::of(self.scopes.element(&element), self.atom);
        let own = if self.atom {
            Vocabulary::Atom
        } else {
            Vocabulary::Rss
        };
        let opens = vocabulary == own
            && match (self.open.last(), element.local()) {
                (Some(Part::Root), "channel") | (Some(Part::Root | Part::Channel), "item") => {
                    !self.atom
                }
                (Some(Part::Root), "entry") => self.atom,
                _ => false,
            };
        if opens {
            return self.open(&element);
        }
        let element = match reader.complete(element) {
            Ok(element) => element,
            Err(error) => {
                self.scopes.leave();
                return self.stopped(reader, error);
            }
        };
        let field = Field::of(vocabulary, element.local());
        match (self.open.last_mut(), field) {
            (Some(Part::Entry(draft)), Some(field)) => {
                Value::of(field, &element, self.text, &self.scopes).into_entry(draft);
            }
            // An RSS feed says what it is in its channel, and an Atom feed
            // in its root.
            (Some(Part::Channel), Some(field)) => {
                Value::of(field, &element, self.text, &self.scopes).into_head(&mut self.head);
            }
            (Some(Part::Root), Some(field)) if self.atom => {
                Value::of(field, &element, self.text, &self.scopes).into_head(&mut self.head);
            }
            _ => {}
        }
        self.scopes.leave();
        Ok(())
    }

    /// Opens the channel or the entry `element` starts. An RSS 1.0 item is
    /// named by its `rdf:about`.
    fn open(&mut self, element: &Element<'t>) -> Result<(), Error> {
        if element.local() == "channel" {
            self.open.push(Part::Channel);
            return Ok(());
        }
        if self.drafts.len().saturating_add(self.unreadable) >= self.most {
            let kind = Kind::TooMany { limit: self.most };
            return Err(Error::new(kind, self.text, element.start_tag().start));
        }
        let about = self.scopes.attribute(element, Space::Rdf, "about");
        self.open.push(Part::Entry(Box::new(Draft {
            entry: Entry {
                id: about.and_then(id),
                ..Entry::default()
            },
            link: None,
        })));
        Ok(())
    }

    /// Goes on past the entry that is open where `error`, which the reader
    /// stopped at, is that it nests too deep: one entry's markup is its
    /// author's, and costs no other entry of the feed.
    fn stopped(
        &mut self,
        reader: &mut Reader<'t>,
        error: lunarlight_xml::Error,
    ) -> Result<(), Error> {
        let deep = matches!(error.reason(), lunarlight_xml::Kind::TooDeep { .. });
        if !deep || !matches!(self.open.last(), Some(Part::Entry(_))) {
            return Err(from_xml(error, self.text));
        }
        self.scopes.leave();
        self.open.pop();
        self.unreadable = self.unreadable.saturating_add(1);
        // Each part that is open is one element.
        reader
            .pass_over(self.open.len())
            .map_err(|error| from_xml(error, self.text))
    }

    /// Closes the innermost part, and keeps it if it is an entry.
    fn end(&mut self) {
        self.scopes.leave();
        if let Some(Part::Entry(draft)) = self.open.pop() {
            self.drafts.push(*draft);
        }
    }
}

/// An identifier as it is written, trimmed, or `None` when nothing is.
fn id(written: &str) -> Option<String> {
    let id = written.trim_ascii();
    (!id.is_empty()).then(|| id.to_owned())
}

/// The text of `element`, in the markup its `type` declares or else in
/// `markup`, if it is text at all. A `title` is one line.
///
/// An Atom `content` with a `src` is held elsewhere, and one of a media
/// type that is no text, such as an image in base64, is not read: neither
/// is a text in the feed. HTML written as elements, rather than escaped,
/// is given as it is written.
fn construct(
    text: &str,
    scopes: &Scopes,
    element: &Element<'_>,
    markup: Markup,
    title: bool,
) -> Option<Text> {
    let declared = scopes
        .attribute(element, Space::None, "type")
        .map(|kind| kind.trim().to_ascii_lowercase());
    let markup = match declared.as_deref() {
        None => markup,
        Some("text" | "text/plain") => Markup::Plain,
        Some("html" | "text/html") => Markup::Html,
        Some("xhtml" | "application/xhtml+xml") => Markup::Xhtml,
        Some(other) if other.starts_with("text/") => Markup::Plain,
        Some(_) => return None,
    };
    if scopes.attribute(element, Space::None, "src").is_some() {
        return None;
    }
    let value = match markup {
        Markup::Html if element.children().next().is_some() => written(text, element),
        Markup::Plain | Markup::Html => element.text(),
        Markup::Xhtml => written(text, wrapped(element)),
    };
    Text::of(markup, &value, title)
}

/// What is written between the tags of `element`, as it is written, with
/// each line's end made `\n`, as XML reads text.
fn written(text: &str, element: &Element<'_>) -> String {
    text.get(element.inner())
        .unwrap_or_default()
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

/// The `div` an Atom XHTML text is wrapped in, which RFC 4287 says is no
/// part of the text, or `element` itself where it holds no one `div` alone.
fn wrapped<'e, 't>(element: &'e Element<'t>) -> &'e Element<'t> {
    let mut held = element.content().iter().filter(|node| match node {
        Node::Text(text) => !text.as_str().trim_ascii().is_empty(),
        Node::Comment(_) | Node::Instruction(_) => false,
        Node::Element(_) | Node::CData(_) | Node::Doctype(_) => true,
    });
    match (held.next(), held.next()) {
        (Some(Node::Element(div)), None) if div.local() == "div" => div,
        _ => element,
    }
}

#[cfg(test)]
mod tests;
