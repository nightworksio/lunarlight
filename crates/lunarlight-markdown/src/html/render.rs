//! Markdown written as HTML: the other way from the three forms HTML is
//! read into.
//!
//! The document is read by [`parse`](crate::parse), with every guard it
//! holds, and its tree written as `CommonMark`'s reference renderer writes
//! it: block for block, each on lines of its own, so that the HTML a
//! document gives is the HTML the `CommonMark` spec shows for it. Text, a
//! code block's lines among it, is written through `lunarlight-xml`'s
//! [`HtmlEscape::text`], with only the `&` and `<` it needs escaped, and an
//! attribute's value through [`HtmlEscape::escape`], both quotes escaped.
//!
//! What a stranger wrote is safe to show by default. Raw HTML in the
//! Markdown is shown as the text it is ([`Raw::Shown`]), and a link or an
//! image with a scheme other than the web's or mail's, `javascript:` and
//! `data:` among them, is its text alone ([`Schemes::Safe`]). A caller
//! that trusts the document says otherwise, each by its own option.
//!
//! A caller that publishes documents as pages of a site names a function
//! each link's target is passed through first ([`Options::links`]), such
//! as one that points a link to `guide.md` at `guide.html`. What it gives
//! back is written as any target is, percent-encoded and held to the
//! schemes taken, so a function cannot write what the document could not.
//!
//! Time is linear in the document, and the tree is walked by a list of its
//! own, so a deep document takes no more stack than a shallow one.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Write as _;

use lunarlight_xml::HtmlEscape;
use markdown::mdast::{
    AlignKind, Code, Definition, FootnoteDefinition, InlineCode, List, ListItem, Node,
};

use crate::escape::SCHEMES;
use crate::{Error, Limits, parse, tree};

/// What a document is read as, and what of it is trusted.
///
/// [`Options::new`] reads `CommonMark` alone, with the default [`Limits`],
/// and trusts nothing: raw HTML is shown as its text and a link keeps only
/// a safe target.
///
/// The options are a value, copied as freely as a number, so the function
/// [`links`](Self::links) names is a plain `fn`, which is `Copy` and has a
/// `Debug`, and not a closure, which would be neither. They have no
/// equality: two pointers to one function need not compare equal, so an
/// answer would say more than it knows.
#[derive(Debug, Clone, Copy, Default)]
pub struct Options {
    reading: crate::Options,
    raw: Raw,
    schemes: Schemes,
    links: Option<Relink>,
}

/// What a link's target is written as, given the target the document
/// writes.
pub type Relink = fn(&str) -> Cow<'_, str>;

/// What is written for HTML in the Markdown, a block of it or a tag
/// within a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Raw {
    /// Its text, escaped, so that it is shown as it is written and nothing
    /// in it runs. A document from anyone is written so.
    #[default]
    Shown,
    /// The HTML as it is written, for a document whose author is trusted
    /// with the page it is shown on. With GitHub's additions, GitHub's tag
    /// filter holds: the `<` of a tag named `iframe`, `noembed`,
    /// `noframes`, `plaintext`, `script`, `style`, `textarea`, `title` or
    /// `xmp` is escaped, so that none of them opens.
    Kept,
}

/// Which targets a link and an image keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Schemes {
    /// A target with no scheme, which is relative to the page, or one to
    /// the web or to mail: `http:`, `https:` or `mailto:`. A link to any
    /// other is its text alone, and an image its description, since a
    /// `javascript:` link runs what it holds and a `data:` one shows what
    /// its author chose under the page's name.
    #[default]
    Safe,
    /// Every target, whatever its scheme: for a document whose author is
    /// trusted.
    Any,
}

impl Options {
    /// `CommonMark` alone, with the default [`Limits`], raw HTML shown as
    /// its text and only safe targets kept.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// With GitHub's additions: tables, task lists, strikethrough,
    /// footnotes and links written as bare addresses.
    #[must_use]
    pub const fn gfm(self) -> Self {
        Self {
            reading: self.reading.gfm(),
            ..self
        }
    }

    /// With front matter, YAML between `---` lines or TOML between `+++`
    /// lines at the start of the document, which is not written.
    #[must_use]
    pub const fn front_matter(self) -> Self {
        Self {
            reading: self.reading.front_matter(),
            ..self
        }
    }

    /// With `limits` in place of the default ones.
    #[must_use]
    pub const fn limits(self, limits: Limits) -> Self {
        Self {
            reading: self.reading.limits(limits),
            ..self
        }
    }

    /// With raw HTML written as `raw` says.
    #[must_use]
    pub const fn raw(self, raw: Raw) -> Self {
        Self { raw, ..self }
    }

    /// With the targets `schemes` says kept.
    #[must_use]
    pub const fn schemes(self, schemes: Schemes) -> Self {
        Self { schemes, ..self }
    }

    /// With each link's target passed through `links` before it is
    /// written: a link's own, one a reference finds in its definition, and
    /// an address GitHub's additions link on their own. An image's target
    /// is written as the document writes it, and so is a footnote's link
    /// within the page.
    ///
    /// `links` is given the target as the document means it, its escapes
    /// and entities read, and gives back the one to write: borrowed where
    /// it is the same. What it gives back is percent-encoded and held to
    /// [`schemes`](Self::schemes) as the document's own would be, so a
    /// function that writes a `javascript:` target writes the link's text
    /// alone under [`Schemes::Safe`].
    ///
    /// ```
    /// use std::borrow::Cow;
    ///
    /// use lunarlight_markdown::html::{self, Options};
    ///
    /// /// A page's HTML where a relative link names its Markdown.
    /// fn paged(target: &str) -> Cow<'_, str> {
    ///     let end = target.find(['?', '#']).unwrap_or(target.len());
    ///     let (path, rest) = target.split_at(end);
    ///     match path.strip_suffix(".md") {
    ///         Some(stem) if !path.contains(':') => Cow::Owned(format!("{stem}.html{rest}")),
    ///         _ => Cow::Borrowed(target),
    ///     }
    /// }
    ///
    /// let text = "[Guide](guide.md#start), [spec](https://example.org/a.md), ![map](map.md)";
    /// assert_eq!(
    ///     html::render(text, Options::new().links(paged))?,
    ///     "<p><a href=\"guide.html#start\">Guide</a>, <a href=\"https://example.org/a.md\">spec</a>, <img src=\"map.md\" alt=\"map\" /></p>\n"
    /// );
    /// # Ok::<(), lunarlight_markdown::Error>(())
    /// ```
    #[must_use]
    pub const fn links(self, links: Relink) -> Self {
        Self {
            links: Some(links),
            ..self
        }
    }
}

/// `markdown` written as an HTML fragment: its blocks, each on lines of its
/// own, as `CommonMark` writes them, and with GitHub's additions where
/// [`Options::gfm`] reads them. A footnote is numbered by its first
/// reference and written in a section after the rest, as GitHub writes it.
///
/// ```
/// use lunarlight_markdown::html::{self, Options, Raw};
///
/// let text = "# Hi\n\nA *new* [release](https://example.org/r) <b>now</b>.\n";
/// assert_eq!(
///     html::render(text, Options::new())?,
///     "<h1>Hi</h1>\n<p>A <em>new</em> <a href=\"https://example.org/r\">release</a> &lt;b>now&lt;/b>.</p>\n"
/// );
/// assert_eq!(
///     html::render("[run](javascript:alert(1)) <b>now</b>", Options::new().raw(Raw::Kept))?,
///     "<p>run <b>now</b></p>\n"
/// );
/// # Ok::<(), lunarlight_markdown::Error>(())
/// ```
///
/// # Errors
///
/// What [`parse`](crate::parse) refuses the document for.
pub fn render(markdown: &str, options: Options) -> Result<String, Error> {
    let root = parse(markdown, &options.reading)?.into_tree();
    let html = Writer::new(markdown, &root, options).write(&root);
    tree::release(root);
    Ok(html)
}

/// Where a footnote and its references point, after the page's own
/// fragment: GitHub's prefix, so that a name in the document takes no id
/// of the page it is shown on.
const PREFIX: &str = "user-content-";
/// What a reference to a footnote is described by, and the heading of
/// their section.
const LABEL: &str = "footnote-label";
/// The heading of the footnotes, which only a screen reader reads.
const NOTES: &str = "Footnotes";
/// What a link back from a footnote says to a screen reader.
const BACK: &str = "Back to content";

/// Where a node is: in a block's place or a line's, in a tight list's
/// item, whose paragraphs have no tags, a task's paragraph with its box
/// still to write, or the last paragraph of a footnote, which ends with
/// the links back to its references.
#[derive(Clone, Copy, Default)]
struct Place {
    flow: bool,
    tight: bool,
    task: Option<bool>,
    note: Option<usize>,
}

impl Place {
    const BLOCK: Self = Self {
        flow: true,
        tight: false,
        task: None,
        note: None,
    };
    const LINE: Self = Self {
        flow: false,
        tight: false,
        task: None,
        note: None,
    };
}

/// What is left to do of a walk.
enum Step<'t> {
    /// Write a node.
    Node(&'t Node, Place),
    /// Write this.
    Write(Cow<'static, str>),
    /// End the line, unless it has just ended.
    Line,
    /// Write the links back to the references of this footnote, after a
    /// space.
    Back(usize),
}

struct Writer<'t> {
    /// The document, for what its tree does not keep.
    source: &'t str,
    raw: Raw,
    schemes: Schemes,
    links: Option<Relink>,
    gfm: bool,
    out: String,
    /// Every definition, by its identifier, the first where two define
    /// the same, as `CommonMark` reads them.
    definitions: BTreeMap<&'t str, &'t Definition>,
    notes: BTreeMap<&'t str, &'t FootnoteDefinition>,
    /// Each footnote referred to, by its identifier, in the order of its
    /// first reference, and how many times.
    called: Vec<(&'t str, usize)>,
}

impl<'t> Writer<'t> {
    fn new(source: &'t str, root: &'t Node, options: Options) -> Self {
        let mut definitions = BTreeMap::new();
        let mut notes = BTreeMap::new();
        tree::walk(root, |node, _| match node {
            Node::Definition(definition) => {
                definitions
                    .entry(definition.identifier.as_str())
                    .or_insert(definition);
            }
            Node::FootnoteDefinition(note) => {
                notes.entry(note.identifier.as_str()).or_insert(note);
            }
            _ => {}
        });
        Self {
            source,
            raw: options.raw,
            schemes: options.schemes,
            links: options.links,
            gfm: options.reading.gfm,
            out: String::new(),
            definitions,
            notes,
            called: Vec::new(),
        }
    }

    fn write(mut self, root: &'t Node) -> String {
        self.run(vec![Step::Node(root, Place::BLOCK)]);
        self.footnotes();
        self.out
    }

    /// Takes the steps of `pending`, the last first, and each step the
    /// steps it leads to.
    fn run(&mut self, mut pending: Vec<Step<'t>>) {
        while let Some(step) = pending.pop() {
            match step {
                Step::Node(node, place) => {
                    let next = self.node(node, place);
                    pending.extend(next.into_iter().rev());
                }
                Step::Write(text) => self.out.push_str(&text),
                Step::Line => self.line(),
                Step::Back(index) => {
                    self.out.push(' ');
                    self.back(index);
                }
            }
        }
    }

    /// Ends the line, unless nothing is written or it has just ended, as
    /// the reference renderer does between blocks.
    fn line(&mut self) {
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
    }

    fn text(&mut self, text: &str) {
        self.out.push_str(&HtmlEscape::new().text(text));
    }

    /// Writes what `node` starts with, and gives the steps that write the
    /// rest of it, in order.
    fn node(&mut self, node: &'t Node, place: Place) -> Vec<Step<'t>> {
        match node {
            Node::Root(_) => children(node, Place::BLOCK).collect(),
            Node::Paragraph(_) if place.tight => children(node, Place::LINE).collect(),
            Node::Paragraph(_) => {
                self.line();
                self.out.push_str("<p>");
                if let Some(checked) = place.task {
                    self.task(checked);
                }
                let mut next: Vec<_> = children(node, Place::LINE).collect();
                next.extend(place.note.map(Step::Back));
                next.extend([Step::Write("</p>".into()), Step::Line]);
                next
            }
            Node::Heading(heading) => {
                self.line();
                let _ = write!(self.out, "<h{}>", heading.depth);
                let mut next: Vec<_> = children(node, Place::LINE).collect();
                next.extend([write(format!("</h{}>", heading.depth)), Step::Line]);
                next
            }
            Node::ThematicBreak(_) => {
                self.line();
                self.out.push_str("<hr />\n");
                Vec::new()
            }
            Node::Blockquote(_) => {
                self.line();
                self.out.push_str("<blockquote>\n");
                closed(children(node, Place::BLOCK), "</blockquote>")
            }
            Node::List(list) => self.list(node, list),
            Node::ListItem(item) => self.item(item, place),
            Node::Code(code) => {
                self.code_block(code);
                Vec::new()
            }
            Node::Html(html) => {
                self.html(&html.value, place);
                Vec::new()
            }
            Node::Text(text) => {
                self.text(&text.value);
                Vec::new()
            }
            Node::InlineCode(code) => {
                self.out.push_str("<code>");
                let code = self.code(code);
                self.text(&code);
                self.out.push_str("</code>");
                Vec::new()
            }
            Node::Break(_) => {
                self.out.push_str("<br />\n");
                Vec::new()
            }
            Node::Emphasis(_) => self.wrapped(node, "em"),
            Node::Strong(_) => self.wrapped(node, "strong"),
            Node::Delete(_) => self.wrapped(node, "del"),
            Node::Link(link) => self.link(node, &link.url, link.title.as_deref()),
            Node::LinkReference(reference) => {
                let (url, title) = self.defined(&reference.identifier);
                self.link(node, url, title)
            }
            Node::Image(image) => {
                self.image(&image.url, &image.alt, image.title.as_deref());
                Vec::new()
            }
            Node::ImageReference(image) => {
                let (url, title) = self.defined(&image.identifier);
                self.image(url, &image.alt, title);
                Vec::new()
            }
            Node::FootnoteReference(reference) => {
                self.call(&reference.identifier);
                Vec::new()
            }
            Node::Table(table) => {
                self.line();
                table_steps(node, &table.align)
            }
            // What shows nothing where it is written: a definition, a
            // footnote's, written after the rest, and front matter. The
            // rest are syntaxes no `Options` reads, and are written as
            // nothing, as a reader of HTML that does not know them would.
            Node::Definition(_)
            | Node::FootnoteDefinition(_)
            | Node::Yaml(_)
            | Node::Toml(_)
            | Node::TableRow(_)
            | Node::TableCell(_)
            | Node::MdxjsEsm(_)
            | Node::MdxJsxFlowElement(_)
            | Node::MdxJsxTextElement(_)
            | Node::MdxFlowExpression(_)
            | Node::MdxTextExpression(_)
            | Node::Math(_)
            | Node::InlineMath(_) => Vec::new(),
        }
    }

    /// A list, tight unless a blank line parts two of its items or two
    /// blocks of one of them, as `CommonMark` reads it.
    fn list(&mut self, node: &'t Node, list: &List) -> Vec<Step<'t>> {
        self.line();
        let tight = !list.spread
            && !list
                .children
                .iter()
                .any(|item| matches!(item, Node::ListItem(item) if item.spread));
        let start = list.start.unwrap_or(1);
        let close = match (list.ordered, start) {
            (false, _) => {
                self.out.push_str("<ul>\n");
                "</ul>"
            }
            (true, 1) => {
                self.out.push_str("<ol>\n");
                "</ol>"
            }
            (true, start) => {
                let _ = writeln!(self.out, "<ol start=\"{start}\">");
                "</ol>"
            }
        };
        let place = Place {
            tight,
            ..Place::BLOCK
        };
        closed(children(node, place), close)
    }

    /// A list's item, whose paragraphs have no tags where its list is
    /// tight. A task's box opens its first paragraph, where the paragraph
    /// has tags, and the item otherwise.
    fn item(&mut self, item: &'t ListItem, place: Place) -> Vec<Step<'t>> {
        self.out.push_str("<li>");
        let mut task = item.checked;
        let mut next = Vec::new();
        for (index, child) in item.children.iter().enumerate() {
            let mut within = Place {
                tight: place.tight,
                ..Place::BLOCK
            };
            if index == 0 && !place.tight && matches!(child, Node::Paragraph(_)) {
                within.task = task.take();
            }
            next.push(Step::Node(child, within));
        }
        if let Some(checked) = task {
            self.task(checked);
        }
        next.extend([Step::Write("</li>".into()), Step::Line]);
        next
    }

    /// A code block, labelled with the first word of its info string,
    /// which the parser keeps as its language, and its lines each ended.
    fn code_block(&mut self, code: &Code) {
        self.line();
        self.out.push_str("<pre><code");
        if let Some(lang) = &code.lang {
            let lang = HtmlEscape::new().escape(lang);
            let _ = write!(self.out, " class=\"language-{lang}\"");
        }
        self.out.push('>');
        if !code.value.is_empty() {
            self.text(&code.value);
            self.out.push('\n');
        }
        self.out.push_str("</code></pre>\n");
    }

    /// Raw HTML, a block of it where `place` is a block's.
    fn html(&mut self, html: &str, place: Place) {
        if place.flow {
            self.line();
        }
        match self.raw {
            Raw::Shown => self.text(html),
            Raw::Kept if self.gfm => self.out.push_str(&filtered(html)),
            Raw::Kept => self.out.push_str(html),
        }
        if place.flow {
            self.line();
        }
    }

    /// What a code span shows, as `CommonMark` reads it (section 6.1):
    /// each line's end a space, then one space taken off each end where
    /// both are spaces and something else is between them.
    ///
    /// The parser keeps the line ends as they are written, and takes the
    /// spaces off only where both ends are spaces as written, so a span
    /// that starts or ends with a line's end is left with both. Which it
    /// did is read from the document: the span as written starts with the
    /// space it took off where its first line is a space longer than the
    /// first line of what it kept.
    fn code(&self, code: &InlineCode) -> String {
        let value = code.value.as_str();
        let spaced = value.replace("\r\n", " ").replace(['\r', '\n'], " ");
        let ends = value.starts_with(['\r', '\n']) || value.ends_with(['\r', '\n']);
        let strips = spaced.starts_with(' ')
            && spaced.ends_with(' ')
            && !spaced.bytes().all(|byte| byte == b' ');
        if !(ends && strips) || self.stripped(code) {
            return spaced;
        }
        spaced
            .get(1..spaced.len().saturating_sub(1))
            .unwrap_or_default()
            .to_owned()
    }

    /// Whether the parser took a space off each end of `code`: whether
    /// its first line as written is a space and the first line of what it
    /// kept.
    fn stripped(&self, code: &InlineCode) -> bool {
        let first = |text: &str| {
            text.split(['\r', '\n'])
                .next()
                .unwrap_or_default()
                .to_owned()
        };
        let start = code.position.as_ref().map_or(0, |at| at.start.offset);
        let written = self.source.get(start..).unwrap_or_default();
        let written = written.trim_start_matches('`');
        first(written) == format!(" {}", first(&code.value))
    }

    /// The target and the title the definition of `identifier` gives. The
    /// parser reads a reference only where a definition has its label.
    fn defined(&self, identifier: &str) -> (&'t str, Option<&'t str>) {
        let definition = self.definitions.get(identifier);
        let url = definition.map_or("", |definition| definition.url.as_str());
        (
            url,
            definition.and_then(|definition| definition.title.as_deref()),
        )
    }

    /// `node`'s children in an element named `name`.
    fn wrapped(&mut self, node: &'t Node, name: &'static str) -> Vec<Step<'t>> {
        let _ = write!(self.out, "<{name}>");
        let mut next: Vec<_> = children(node, Place::LINE).collect();
        next.push(write(format!("</{name}>")));
        next
    }

    /// A task's box, which a reader sees and cannot change.
    fn task(&mut self, checked: bool) {
        self.out.push_str("<input type=\"checkbox\" disabled=\"\"");
        if checked {
            self.out.push_str(" checked=\"\"");
        }
        self.out.push_str(" /> ");
    }

    /// A link to `url`, as the caller's [`Options::links`] writes it,
    /// around `node`'s children, or the children alone where the target is
    /// not kept.
    fn link(&mut self, node: &'t Node, url: &str, title: Option<&str>) -> Vec<Step<'t>> {
        let mut next: Vec<_> = children(node, Place::LINE).collect();
        let url = self.links.map_or(Cow::Borrowed(url), |links| links(url));
        if let Some(target) = self.target(&url) {
            let _ = write!(
                self.out,
                "<a href=\"{}\"",
                HtmlEscape::new().escape(&target)
            );
            self.title(title);
            self.out.push('>');
            next.push(Step::Write("</a>".into()));
        }
        next
    }

    /// An image of `url` described by `alt`, or its description alone
    /// where the target is not kept.
    fn image(&mut self, url: &str, alt: &str, title: Option<&str>) {
        let Some(target) = self.target(url) else {
            self.text(alt);
            return;
        };
        let escape = HtmlEscape::new();
        let _ = write!(
            self.out,
            "<img src=\"{}\" alt=\"{}\"",
            escape.escape(&target),
            escape.escape(alt)
        );
        self.title(title);
        self.out.push_str(" />");
    }

    fn title(&mut self, title: Option<&str>) {
        if let Some(title) = title {
            let _ = write!(self.out, " title=\"{}\"", HtmlEscape::new().escape(title));
        }
    }

    /// `url` as a link or an image is written with, or nothing where the
    /// schemes taken do not keep it.
    fn target(&self, url: &str) -> Option<String> {
        let url = normalized(url);
        (self.schemes == Schemes::Any || safe(&url)).then_some(url)
    }

    /// A reference to a footnote: its number, linked to the footnote. The
    /// parser reads `[^label]` as one only where a footnote has its label.
    fn call(&mut self, identifier: &'t str) {
        let found = self
            .called
            .iter()
            .position(|(called, _)| *called == identifier);
        let index = found.unwrap_or_else(|| {
            self.called.push((identifier, 0));
            self.called.len().saturating_sub(1)
        });
        let calls = self.called.get_mut(index).map_or(1, |(_, calls)| {
            *calls = calls.saturating_add(1);
            *calls
        });
        let id = fragment(identifier);
        let again = if calls > 1 {
            format!("-{calls}")
        } else {
            String::new()
        };
        let _ = write!(
            self.out,
            "<sup><a href=\"#{PREFIX}fn-{id}\" id=\"{PREFIX}fnref-{id}{again}\" data-footnote-ref=\"\" aria-describedby=\"{LABEL}\">{}</a></sup>",
            index.saturating_add(1)
        );
    }

    /// The section of footnotes, each referred to in the order of its
    /// first reference. A footnote referred to only from another is
    /// numbered after those the document refers to.
    fn footnotes(&mut self) {
        if self.called.is_empty() {
            return;
        }
        self.line();
        let _ = write!(
            self.out,
            "<section data-footnotes=\"\" class=\"footnotes\"><h2 id=\"{LABEL}\" class=\"sr-only\">{NOTES}</h2>\n<ol>"
        );
        let mut index = 0;
        while let Some((identifier, _)) = self.called.get(index).copied() {
            // Every footnote referred to is defined: see `call`.
            let blocks = self
                .notes
                .get(identifier)
                .map_or(&[][..], |note| &note.children[..]);
            let _ = write!(
                self.out,
                "\n<li id=\"{PREFIX}fn-{}\">\n",
                fragment(identifier)
            );
            let last = blocks.len().saturating_sub(1);
            let mut ends = false;
            let steps = blocks.iter().enumerate().map(|(at, child)| {
                let mut place = Place::BLOCK;
                if at == last && matches!(child, Node::Paragraph(_)) {
                    place.note = Some(index);
                    ends = true;
                }
                Step::Node(child, place)
            });
            let mut steps: Vec<_> = steps.collect();
            steps.reverse();
            self.run(steps);
            if !ends {
                self.line();
                self.back(index);
            }
            self.line();
            self.out.push_str("</li>");
            index = index.saturating_add(1);
        }
        self.out.push_str("\n</ol>\n</section>\n");
    }

    /// The links back from the footnote numbered `index` to each of its
    /// references.
    fn back(&mut self, index: usize) {
        let (identifier, calls) = self.called.get(index).copied().unwrap_or_default();
        let id = fragment(identifier);
        for call in 1..=calls {
            if call > 1 {
                self.out.push(' ');
            }
            let (again, mark) = if call > 1 {
                (format!("-{call}"), format!("<sup>{call}</sup>"))
            } else {
                (String::new(), String::new())
            };
            let _ = write!(
                self.out,
                "<a href=\"#{PREFIX}fnref-{id}{again}\" data-footnote-backref=\"\" aria-label=\"{BACK}\" class=\"data-footnote-backref\">↩{mark}</a>"
            );
        }
    }
}

fn write<'t>(text: String) -> Step<'t> {
    Step::Write(Cow::Owned(text))
}

/// The steps of `node`'s children, each in `place`.
fn children(node: &Node, place: Place) -> impl Iterator<Item = Step<'_>> {
    node.children()
        .into_iter()
        .flatten()
        .map(move |child| Step::Node(child, place))
}

/// The steps of a container's blocks, then its end tag on a line of its
/// own.
fn closed<'t>(blocks: impl Iterator<Item = Step<'t>>, close: &'static str) -> Vec<Step<'t>> {
    let mut next: Vec<_> = blocks.collect();
    next.extend([Step::Line, Step::Write(close.into()), Step::Line]);
    next
}

/// The steps of a table: its first row as its head, the rest as its body,
/// and every row of as many cells as the head, as GitHub reads a table: a
/// row with fewer has empty cells added, and one with more loses the rest.
fn table_steps<'t>(table: &'t Node, align: &[AlignKind]) -> Vec<Step<'t>> {
    let mut next = vec![Step::Write("<table>\n<thead>\n".into())];
    let rows: Vec<&Node> = table.children().into_iter().flatten().collect();
    for (index, row) in rows.iter().enumerate() {
        if index == 1 {
            next.push(Step::Write("<tbody>\n".into()));
        }
        let cell = if index == 0 { "th" } else { "td" };
        next.push(Step::Write("<tr>\n".into()));
        let mut cells = row.children().into_iter().flatten();
        for align in align {
            let align = match align {
                AlignKind::Left => " align=\"left\"",
                AlignKind::Right => " align=\"right\"",
                AlignKind::Center => " align=\"center\"",
                AlignKind::None => "",
            };
            next.push(write(format!("<{cell}{align}>")));
            if let Some(cell) = cells.next() {
                next.extend(children(cell, Place::LINE));
            }
            next.extend([write(format!("</{cell}>")), Step::Line]);
        }
        next.push(Step::Write("</tr>\n".into()));
        if index == 0 {
            next.push(Step::Write("</thead>\n".into()));
        }
    }
    if rows.len() > 1 {
        next.push(Step::Write("</tbody>\n".into()));
    }
    next.push(Step::Write("</table>\n".into()));
    next
}

/// `url` as `CommonMark`'s reference renderer writes a target: each byte
/// that is not ASCII, or that no part of a URL is written with as it is,
/// percent-encoded, and a `%` kept where two hexadecimal digits follow it,
/// so that a target already encoded reads as it did.
fn normalized(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    let mut encoded: u8 = 0;
    for (at, character) in url.char_indices() {
        let escape = character == '%'
            && url.get(at.saturating_add(1)..).is_some_and(|rest| {
                rest.bytes().take(2).filter(u8::is_ascii_hexdigit).count() == 2
            });
        if escape {
            encoded = 2;
            out.push('%');
        } else if encoded > 0 || character.is_ascii_alphanumeric() || KEPT.contains(character) {
            encoded = encoded.saturating_sub(1);
            out.push(character);
        } else {
            let mut bytes = [0; 4];
            for byte in character.encode_utf8(&mut bytes).bytes() {
                let _ = write!(out, "%{byte:02X}");
            }
        }
    }
    out
}

/// What a URL is written with as it is, beside letters and digits: what
/// RFC 3986 reserves, and what it leaves unreserved.
const KEPT: &str = ";/?:@&=+$,-_.!~*'()#";

/// Whether `url` has no scheme, so that it is relative to the page, or a
/// scheme of the web or mail. A scheme is what comes before a `:` that no
/// `/`, `?` or `#` comes before.
fn safe(url: &str) -> bool {
    let end = url.find(['/', '?', '#']).unwrap_or(url.len());
    if !url.get(..end).is_some_and(|start| start.contains(':')) {
        return true;
    }
    SCHEMES.iter().any(|scheme| {
        url.get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

/// A footnote's identifier as a part of an id and of a fragment: in lower
/// case, percent-encoded as a target is, and escaped as a value.
fn fragment(identifier: &str) -> String {
    HtmlEscape::new()
        .escape(&normalized(&identifier.to_lowercase()))
        .into_owned()
}

/// The tags GitHub's tag filter keeps from opening.
const FILTERED: [&str; 9] = [
    "iframe",
    "noembed",
    "noframes",
    "plaintext",
    "script",
    "style",
    "textarea",
    "title",
    "xmp",
];

/// `html` with the `<` of each start or end tag [`FILTERED`] names escaped:
/// a tag whose name is followed by white space, `/`, `>` or the end.
fn filtered(html: &str) -> Cow<'_, str> {
    let opens = |at: usize| {
        let rest = html.get(at.saturating_add(1)..).unwrap_or_default();
        let rest = rest.strip_prefix('/').unwrap_or(rest);
        let length = rest.bytes().take_while(u8::is_ascii_alphabetic).count();
        let after = rest.as_bytes().get(length);
        rest.get(..length)
            .is_some_and(|name| FILTERED.iter().any(|tag| tag.eq_ignore_ascii_case(name)))
            && after.is_none_or(|byte| b"\t\n\x0c\r />".contains(byte))
    };
    let tags: Vec<usize> = html
        .match_indices('<')
        .map(|(at, _)| at)
        .filter(|at| opens(*at))
        .collect();
    if tags.is_empty() {
        return Cow::Borrowed(html);
    }
    let mut out = String::with_capacity(html.len());
    let mut from = 0;
    for at in tags {
        out.push_str(html.get(from..at).unwrap_or_default());
        out.push_str("&lt;");
        from = at.saturating_add(1);
    }
    out.push_str(html.get(from..).unwrap_or_default());
    Cow::Owned(out)
}

#[cfg(test)]
mod tests;
