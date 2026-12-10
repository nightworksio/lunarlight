//! HTML that a stranger wrote, read into Markdown, into plain text, or into
//! one line of text: the body of a feed's entry, or its title.
//!
//! The HTML is read by `lunarlight-xml`'s reader, which follows WHATWG's
//! tokenizer and implies the ends HTML implies. Nothing in it is run or
//! fetched: a script, a style, a template, a frame, an object, a
//! `noscript`, an SVG drawing and the document's head are left out with
//! everything they hold, and an image is its description. Paragraphs,
//! headings, emphasis, code, lists, quotes and line breaks are kept, and so
//! is a link to the web or to mail with its target. A link to anywhere
//! else, `javascript:` among them, is its text alone, and a target is
//! percent-encoded past anything that could end it, with a backslash
//! before an `&` that would otherwise be read as a character reference.
//!
//! The Markdown says what the HTML showed and nothing more: its text is
//! escaped wherever Markdown would read it as markup, so a reader of the
//! Markdown finds no HTML in it and no link that was not a link in the
//! HTML. A tag the text ends in is dropped, as a browser drops it. The
//! size and the depth of what is read are bounded by [`Limits`], and time
//! and memory are linear in the text times the depth.
//!
//! Preformatted text is a fenced code block, whose lines are not escaped.
//! Where those lines would make the Markdown one that
//! [`parse`](crate::parse) refuses as [`Kind::LooseUnderline`], each line
//! of every such text is written as code spans instead, ended by a hard
//! break, so that the Markdown reads back.
//!
//! ```
//! use lunarlight_markdown::{Limits, html};
//!
//! let entry = "<p>A <b>bold</b> <a href=\"https://example.org/r\">release</a>.<script>steal()</script></p>";
//! assert_eq!(
//!     html::markdown(entry, Limits::default())?,
//!     "A **bold** [release](https://example.org/r)."
//! );
//! assert_eq!(
//!     html::text(entry, Limits::default())?,
//!     "A bold release (https://example.org/r)."
//! );
//! assert_eq!(html::line("<h1>Release&nbsp;<i>1.0</i></h1>", Limits::default())?, "Release 1.0");
//! # Ok::<(), lunarlight_markdown::Error>(())
//! ```

use std::fmt::Write as _;

use lunarlight_xml::{Element, Event, Options, Reader};

use crate::chat::escape::{SCHEMES, escaped_before, safe_url};
use crate::{Error, Kind, Limits, guard};

/// `html` as Markdown: paragraphs, headings, emphasis, code, lists, quotes
/// and links to the web or mail kept; scripts, styles and the other
/// elements that show nothing left out with what they hold; and the text
/// escaped so that nothing in it reads as markup.
///
/// Preformatted text is a fenced code block, or code spans a line apiece
/// where a block would keep the Markdown from being read back.
///
/// # Errors
///
/// [`Kind::TooLarge`] for HTML longer than the limits allow, and
/// [`Kind::TooDeep`] for elements nested deeper.
pub fn markdown(html: &str, limits: Limits) -> Result<String, Error> {
    let fenced = read(html, limits, Writer::new(Form::Markdown))?;
    if !guard::loose(&fenced) {
        return Ok(fenced);
    }
    // Outside a code block, a line of `-` is a rule, with a blank line or
    // a bare `>` on each side, and no line starts with `[`, which text
    // escapes. Only a code block's lines can make such an underline, then,
    // and code spans make none.
    read(html, limits, Writer::new(Form::Markdown).spanned())
}

/// `html` as plain text: each block on lines of its own, a list's items
/// behind their bullets or numbers, a quote behind `> `, and a link's
/// target after its text in parentheses where the text is not the target
/// itself. Nothing in it is escaped: it is shown as it is.
///
/// # Errors
///
/// As [`markdown`](fn@markdown).
pub fn text(html: &str, limits: Limits) -> Result<String, Error> {
    read(html, limits, Writer::new(Form::Text))
}

/// `html` as one line of plain text, for a title or a name: its text alone,
/// every run of white space one space, and no link's target.
///
/// # Errors
///
/// As [`markdown`](fn@markdown).
pub fn line(html: &str, limits: Limits) -> Result<String, Error> {
    let text = read(html, limits, Writer::new(Form::Line))?;
    Ok(text.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// What HTML is read into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Form {
    Markdown,
    Text,
    Line,
}

/// Elements whose content is never shown as text: left out with it.
const DROPPED: [&str; 8] = [
    "script", "style", "template", "iframe", "object", "noscript", "svg", "head",
];
/// Elements that end a paragraph.
const BLOCKS: [&str; 15] = [
    "p",
    "div",
    "section",
    "article",
    "header",
    "footer",
    "figure",
    "figcaption",
    "table",
    "tr",
    "dl",
    "dt",
    "dd",
    "details",
    "summary",
];
/// What Markdown reads as markup wherever it is in text: escaped there. An
/// `&` is markup only where it starts a character reference, and is
/// escaped there alone ([`reference`]).
const MARKUP: [char; 11] = ['\\', '`', '*', '_', '[', ']', '<', '>', '#', '~', '|'];
/// The most digits of a decimal reference `CommonMark` reads, `&#1234567;`.
const DECIMAL: usize = 7;
/// The most digits of a hexadecimal reference `CommonMark` reads, `&#x10FFFF;`.
const HEXADECIMAL: usize = 6;
/// The shortest fence around preformatted text.
const FENCE: usize = 3;
/// The most digits Markdown reads in a list item's number: a longer
/// number and its dot are text.
const DIGITS: usize = 9;
/// The largest number a list item is written with, of [`DIGITS`] digits.
/// Markdown takes only a list's first number, and counts on from it, so a
/// list numbered past it is still a list, though it shows other numbers.
const LARGEST: u64 = 999_999_999;

fn read(html: &str, limits: Limits, mut writer: Writer) -> Result<String, Error> {
    if html.len() > limits.most_bytes() {
        let kind = Kind::TooLarge {
            limit: limits.most_bytes(),
        };
        return Err(Error::new(kind, html, limits.most_bytes()));
    }
    let mut reader = Reader::new(html, Options::new(limits.most_depth()).html());
    loop {
        match reader.read() {
            Ok(Event::Start(element)) => writer.start(&element),
            Ok(Event::End(_)) => writer.end(),
            Ok(Event::Text(text) | Event::CData(text)) => writer.text(text.as_str()),
            Ok(Event::Eof) => break,
            Ok(_) => {}
            Err(error) => match error.reason() {
                lunarlight_xml::Kind::TooDeep { limit } => {
                    return Err(Error::new(Kind::TooDeep { limit }, html, error.at()));
                }
                // A tag the text ends in, which a browser drops: nothing
                // else in HTML is refused.
                _ => break,
            },
        }
    }
    Ok(writer.finish())
}

/// `text` with what Markdown would read as markup escaped. At the start of
/// a block, a `-`, `+` or `=` and the dot or parenthesis after a number are
/// escaped too, since there they would start a list or a heading.
///
/// An `&` is escaped where a reference starts at it in what is written,
/// and any other is left as it is: a `#` is escaped, so no numeric one
/// does. One that text written later ends as a reference, `a &` and
/// `copy;` with an element that adds nothing between them, is escaped once
/// that text is written ([`Writer::text`]).
fn escaped(text: &str, fresh: bool) -> String {
    let mut out = String::with_capacity(text.len());
    let digits = text.chars().take_while(char::is_ascii_digit).count();
    for (index, character) in text.chars().enumerate() {
        let starts = fresh
            && ((index == 0 && matches!(character, '-' | '+' | '='))
                || (index == digits
                    && (1..=DIGITS).contains(&digits)
                    && matches!(character, '.' | ')')));
        if starts || MARKUP.contains(&character) {
            out.push('\\');
        }
        out.push(character);
    }
    escaped_before(&out, reference)
}

/// Whether `after`, what follows an `&`, makes it a character reference
/// that `CommonMark` decodes (section 6.2): a name HTML gives a character,
/// one to seven decimal digits after `#`, or one to six hexadecimal digits
/// after `#x` or `#X`, then a `;`. `CommonMark` decodes no other `&...;`, so
/// `&mystery;` is text as it is written.
fn reference(after: &str) -> bool {
    let Some((body, _)) = after.split_once(';') else {
        return false;
    };
    let within = |digits: &str, most: usize, of: fn(&u8) -> bool| {
        (1..=most).contains(&digits.len()) && digits.as_bytes().iter().all(of)
    };
    match body.strip_prefix('#') {
        Some(number) => match number.strip_prefix(['x', 'X']) {
            Some(hexadecimal) => within(hexadecimal, HEXADECIMAL, u8::is_ascii_hexdigit),
            None => within(number, DECIMAL, u8::is_ascii_digit),
        },
        None => lunarlight_xml::html::is_reference_name(body),
    }
}

/// Whether `after`, what follows an `&` to the end of what is written, is
/// what a reference starts with and no more, so that text written after it
/// could make it one.
fn unfinished(after: &str) -> bool {
    after
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'#')
}

/// `url` with a backslash before each `&` that starts a character
/// reference `CommonMark` decodes, which it decodes in a link's target as in
/// its text: `?a=1&lt;b` would lead to `?a=1<b`, a place its author did
/// not name. Any other `&` is left as it is, so that a query reads as it
/// was written.
fn unreferenced(url: &str) -> String {
    escaped_before(url, reference)
}

/// A list open: numbered from the next number, or not; how wide the
/// marker of the last of its items still written is, which every line
/// that item holds after its first is indented by; and how many quotes
/// were open around it. A quote's lines are indented apart from what is
/// around it, so only a list in the same quote indents a line.
struct List {
    next: Option<u64>,
    last: Option<usize>,
    quotes: usize,
}

/// An element open, and, for a list item, where it is written.
struct Open {
    name: String,
    item: Option<Item>,
}

/// Where a list item's line starts in the output, and where its text
/// starts, after its marker and a space. Whether it is in a list of its
/// own, which ends with it, and how wide its list's last item still
/// written was before it, so that an item that holds nothing can be taken
/// out as if it had never been written.
#[derive(Clone, Copy)]
struct Item {
    start: usize,
    body: usize,
    alone: bool,
    before: Option<usize>,
}

/// A quote open: where it starts in the output, how far each of its lines
/// is indented, which is the indent of the items it is in, and whether its
/// first line is written beside the markers of items, and so is indented
/// already.
#[derive(Clone, Copy)]
struct Quote {
    start: usize,
    indent: usize,
    beside: bool,
}

/// A link open: its target where it keeps one, and where its text starts.
struct Link {
    target: Option<String>,
    from: usize,
}

/// What is written so far, and where in the HTML it is.
struct Writer {
    form: Form,
    out: String,
    /// The elements open, but for those left out.
    open: Vec<Open>,
    /// How deep within an element that is left out the reader is.
    dropped: usize,
    lists: Vec<List>,
    links: Vec<Link>,
    /// Each quote open, or nothing for one opened within a link, which is
    /// written without its prefix.
    quotes: Vec<Option<Quote>>,
    /// How many `pre` are open, and the text they hold.
    preformatted: usize,
    held: String,
    /// How many `code` are open, and where the last code span ended.
    code: usize,
    span_end: Option<usize>,
    /// Whether preformatted text is written as code spans, a line apiece,
    /// rather than as a fenced code block.
    spanned: bool,
    /// Whether the next text starts a block, a list item or a heading.
    fresh: bool,
    /// Where a list item or the start of a list ended a block without a
    /// blank line, which text written there starts after: text is a block
    /// of its own beside an item, but the next item follows on the next
    /// line, or the list would read as loose.
    broken: Option<usize>,
    /// Whether the line of a heading is being written, which a break would
    /// end with the heading's text still to come.
    heading: bool,
    /// How many breaks came on a line that holds nothing yet, after a
    /// break: each is a line of a backslash alone, written once text
    /// follows in the paragraph, as a backslash that ends a paragraph is no
    /// break but itself.
    breaks: usize,
    /// Where an `&` was written last that text written after it could
    /// still make a reference of, unescaped.
    unfinished: Option<usize>,
}

impl Writer {
    const fn new(form: Form) -> Self {
        Self {
            form,
            out: String::new(),
            open: Vec::new(),
            dropped: 0,
            lists: Vec::new(),
            links: Vec::new(),
            quotes: Vec::new(),
            preformatted: 0,
            held: String::new(),
            code: 0,
            span_end: None,
            spanned: false,
            fresh: true,
            broken: None,
            heading: false,
            breaks: 0,
            unfinished: None,
        }
    }

    /// The same writer, writing preformatted text as code spans.
    const fn spanned(mut self) -> Self {
        self.spanned = true;
        self
    }

    fn start(&mut self, element: &Element<'_>) {
        let name = element.name().to_ascii_lowercase();
        if self.dropped > 0 || DROPPED.contains(&name.as_str()) {
            self.dropped = self.dropped.saturating_add(1);
            return;
        }
        let item = self.opened(&name, element);
        self.open.push(Open { name, item });
    }

    fn end(&mut self) {
        if self.dropped > 0 {
            self.dropped = self.dropped.saturating_sub(1);
        } else if let Some(open) = self.open.pop() {
            self.shut(&open);
        }
    }

    /// The Markdown, with every element still open closed: after a tag the
    /// text ends in, the reader stops with them open.
    fn finish(mut self) -> String {
        while let Some(open) = self.open.pop() {
            self.shut(&open);
        }
        self.out.trim().to_owned()
    }

    fn shut(&mut self, open: &Open) {
        self.close(&open.name);
        if let Some(item) = open.item {
            self.emptied(item);
            if item.alone {
                self.lists.pop();
            }
            self.broken = Some(self.out.len());
        }
    }

    /// A list item that holds nothing taken out of the Markdown, marker and
    /// all. Its marker alone would be a line of `-`, or a number and a dot,
    /// which Markdown reads as an underline that makes a heading of the
    /// line above, or as more of that line's paragraph: an empty item
    /// cannot start a list there. A number it took is still taken, so the
    /// items after it keep the numbers the HTML shows. Plain text keeps the
    /// marker, as a browser shows it.
    fn emptied(&mut self, item: Item) {
        let empty = self
            .out
            .get(item.body..)
            .is_some_and(|rest| rest.trim().is_empty());
        if self.form == Form::Markdown && empty {
            self.out.truncate(item.start);
            self.fresh = true;
            if let Some(list) = self.lists.last_mut() {
                list.last = item.before;
            }
        }
    }

    /// Whether a link that keeps its target is open: a block within it is
    /// written as a space, so that the link stays on one line.
    fn linking(&self) -> bool {
        self.links.iter().any(|link| link.target.is_some())
    }

    /// Whether the line being written holds nothing yet but the indent and
    /// the markers of the list items it starts, in Markdown: whether what
    /// was written last is the marker of an item still open.
    ///
    /// A block that starts there is written on that line. Its marker alone
    /// on a line of its own would be a line of `-`, which Markdown reads as
    /// the underline of a heading of the line above, or a number and a dot,
    /// which it reads as more of that line's paragraph; beside the block it
    /// starts the item the block is in: `- - x`, `- > q`, `1. 1. x`. The
    /// block's lines after the first are indented by the item's
    /// [`depth`](Self::depth), so that they stay in the item.
    ///
    /// Where each marker ends is kept as it is written, not read back from
    /// the line: an item's text can look like a marker, as ten digits and
    /// a dot do, which Markdown reads as text.
    fn beside(&self) -> bool {
        self.form == Form::Markdown
            && self
                .open
                .iter()
                .any(|open| open.item.is_some_and(|item| item.body == self.out.len()))
    }

    /// How far a line that the items open hold is indented: the width of
    /// the marker of each list in the innermost quote but the `skip`
    /// innermost, which is where the text of the innermost item starts.
    fn depth(&self, skip: usize) -> usize {
        let quotes = self.quotes.len();
        self.lists
            .iter()
            .rev()
            .filter(|list| list.quotes == quotes)
            .skip(skip)
            .map(|list| list.last.unwrap_or_default())
            .sum()
    }

    /// The indent of the items open, where a line of Markdown starts, so
    /// that a block after an item's first stays in the item. It is written
    /// only before what follows it on the line, so that no line is left
    /// holding nothing but spaces.
    fn lead(&mut self) {
        if self.form == Form::Markdown && self.out.ends_with('\n') {
            let indent = " ".repeat(self.depth(0));
            self.out.push_str(&indent);
        }
    }

    /// Inline content about to be written: after a blank line where a
    /// list item or the start of a list ended a block there, and indented
    /// into the items open where it starts a line.
    fn inline(&mut self) {
        if self.broken == Some(self.out.len()) {
            self.block();
        }
        for _ in 0..std::mem::take(&mut self.breaks) {
            self.lead();
            self.out.push_str("\\\n");
        }
        self.lead();
    }

    /// A line break. In Markdown it ends the line of text being written
    /// with two spaces. On a line that holds nothing yet it is held until
    /// text follows where a break ended the line above, and is nothing at
    /// the start of a block, where Markdown has no break. Where a list item
    /// or the start of a list ended a block, it starts one.
    fn broke(&mut self) {
        if self.form == Form::Markdown {
            if self.broken == Some(self.out.len()) {
                self.block();
            }
            self.trim_end();
            if !self.out.is_empty() && !self.out.ends_with('\n') {
                self.out.push_str("  \n");
            } else if self.out.ends_with("  \n") || self.out.ends_with("\\\n") {
                self.breaks = self.breaks.saturating_add(1);
            }
        } else {
            self.trim_end();
            self.out.push('\n');
        }
        self.fresh = true;
    }

    fn trim_end(&mut self) {
        let kept = self.out.trim_end_matches([' ', '\t']).len();
        self.out.truncate(kept);
    }

    fn block(&mut self) {
        if self.linking() {
            self.space();
            return;
        }
        self.heading = false;
        self.breaks = 0;
        if self.beside() {
            self.fresh = true;
            return;
        }
        self.trim_end();
        self.fresh = true;
        if self.out.is_empty() {
            return;
        }
        while !self.out.ends_with("\n\n") {
            self.out.push('\n');
        }
    }

    fn line(&mut self) {
        if self.linking() {
            self.space();
            return;
        }
        self.heading = false;
        self.breaks = 0;
        if self.beside() {
            self.fresh = true;
            return;
        }
        self.trim_end();
        self.fresh = true;
        if !self.out.is_empty() && !self.out.ends_with('\n') {
            self.out.push('\n');
        }
    }

    /// A space, unless one is there, a line has just started, or a link's
    /// text has.
    fn space(&mut self) {
        let opened = self
            .links
            .last()
            .is_some_and(|link| link.from == self.out.len());
        if !self.out.is_empty() && !self.out.ends_with([' ', '\n']) && !opened {
            self.out.push(' ');
        }
    }

    fn text(&mut self, raw: &str) {
        if self.dropped > 0 {
            return;
        }
        if self.preformatted > 0 {
            self.held.push_str(raw);
            return;
        }
        let words: Vec<&str> = raw
            .split(|character: char| character.is_ascii_whitespace())
            .filter(|word| !word.is_empty())
            .collect();
        if words.is_empty() {
            self.space();
            return;
        }
        self.inline();
        if raw.starts_with(|character: char| character.is_ascii_whitespace()) {
            self.space();
        }
        let joined = words.join(" ");
        if self.code > 0 && self.form == Form::Markdown {
            self.spans(&joined);
        } else if self.form == Form::Markdown {
            let fresh = self.fresh && (self.out.is_empty() || self.out.ends_with(['\n', ' ']));
            let written = escaped(&joined, fresh);
            let from = self.out.len();
            self.out.push_str(&written);
            self.finish_reference(from);
        } else {
            self.out.push_str(&joined);
        }
        self.fresh = false;
        if raw.ends_with(|character: char| character.is_ascii_whitespace()) {
            self.out.push(' ');
        }
    }

    /// The `&` written before `from` that the text written since made a
    /// reference of, escaped, and the last one written since that text
    /// written later could still make one of. Text is the one thing
    /// written that a reference is made of: anything else written between
    /// holds a character no reference does, and leaves the `&` as it is.
    fn finish_reference(&mut self, from: usize) {
        let held = self
            .unfinished
            .take()
            .filter(|at| *at < from && self.out.as_bytes().get(*at) == Some(&b'&'));
        if let Some(at) = held {
            let after = self.out.get(at.saturating_add(1)..).unwrap_or_default();
            if reference(after) {
                self.out.insert(at, '\\');
                self.shift(at);
            } else if unfinished(after) {
                self.unfinished = Some(at);
                return;
            }
        }
        let written = self.out.get(from..).unwrap_or_default();
        self.unfinished = written
            .rfind('&')
            .filter(|at| {
                !written
                    .get(..*at)
                    .is_some_and(|before| before.ends_with('\\'))
            })
            .filter(|at| unfinished(written.get(at.saturating_add(1)..).unwrap_or_default()))
            .map(|at| from.saturating_add(at));
    }

    /// Every place kept in the output after `at` moved on by the one
    /// character written at it.
    fn shift(&mut self, at: usize) {
        let moved = |place: &mut usize| {
            if *place > at {
                *place = place.saturating_add(1);
            }
        };
        for link in &mut self.links {
            moved(&mut link.from);
        }
        for item in self.open.iter_mut().filter_map(|open| open.item.as_mut()) {
            moved(&mut item.start);
            moved(&mut item.body);
        }
        for quote in self.quotes.iter_mut().flatten() {
            moved(&mut quote.start);
        }
        for place in [&mut self.span_end, &mut self.broken].into_iter().flatten() {
            moved(place);
        }
    }

    /// `code` as code spans: one span between each two backticks in it,
    /// and each backtick escaped between them, so that no backtick in the
    /// code ends a span early. A span written straight after another is
    /// joined to it.
    fn spans(&mut self, code: &str) {
        for (index, piece) in code.split('`').enumerate() {
            if index > 0 {
                self.out.push_str("\\`");
            }
            if piece.is_empty() {
                continue;
            }
            if self.span_end == Some(self.out.len()) {
                self.out.pop();
            } else {
                self.out.push('`');
            }
            self.out.push_str(piece);
            self.out.push('`');
            self.span_end = Some(self.out.len());
        }
    }

    /// The preformatted text held, as a fenced code block in Markdown, and
    /// as it is in text. The line feed straight after `<pre>` is left out,
    /// as a browser leaves it out.
    fn fenced(&mut self) {
        let held = std::mem::take(&mut self.held);
        let code = held.strip_prefix('\n').unwrap_or(&held);
        let code = code.strip_suffix('\n').unwrap_or(code);
        self.block();
        self.lead();
        let indent = match self.form {
            Form::Markdown => " ".repeat(self.depth(0)),
            Form::Text | Form::Line => String::new(),
        };
        if self.form == Form::Markdown && self.spanned {
            self.lines(code, &indent);
        } else if self.form == Form::Markdown {
            let longest = code
                .split(|character| character != '`')
                .map(str::len)
                .max()
                .unwrap_or_default();
            let fence = "`".repeat(longest.saturating_add(1).max(FENCE));
            self.out.push_str(&fence);
            for line in code.split('\n') {
                self.out.push('\n');
                if !line.is_empty() {
                    self.out.push_str(&indent);
                }
                self.out.push_str(line);
            }
            let _ = write!(self.out, "\n{indent}{fence}");
        } else {
            self.out.push_str(code);
        }
        self.block();
    }

    /// `code` as code spans, a line of it to a line, each but the last
    /// ended by a backslash, a hard break. An empty line is the backslash
    /// alone, which keeps the paragraph going where a blank line would end
    /// it. No line starts with anything but a backtick or a backslash, so
    /// none is an underline, or what one underlines. The empty lines it
    /// ends with are left out, as a backslash that ends a paragraph is no
    /// break but itself. Each line but the first is indented by `indent`.
    fn lines(&mut self, code: &str, indent: &str) {
        for (index, line) in code.trim_end_matches('\n').split('\n').enumerate() {
            if index > 0 {
                self.out.push_str("\\\n");
                self.out.push_str(indent);
            }
            self.spans(line);
        }
    }

    fn mark(&mut self, mark: &str) {
        if self.form == Form::Markdown {
            self.out.push_str(mark);
        }
    }

    /// The mark that opens emphasis, as inline content.
    fn open_mark(&mut self, mark: &str) {
        if self.form == Form::Markdown {
            self.inline();
            self.out.push_str(mark);
        }
    }

    /// The element `name` begun, and where it is a list item begun, where
    /// that item is.
    fn opened(&mut self, name: &str, element: &Element<'_>) -> Option<Item> {
        if self.preformatted > 0 {
            match name {
                "pre" => self.preformatted = self.preformatted.saturating_add(1),
                "br" => self.held.push('\n'),
                _ => {}
            }
            return None;
        }
        // Within a link nothing may start a line: a line that a list item,
        // a heading or a fence starts ends the paragraph the link's text is
        // in, and what follows is read again as markup of its own.
        let starts_a_line = matches!(
            name,
            "br" | "hr" | "li" | "pre" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"
        );
        if starts_a_line && self.linking() {
            self.space();
            return None;
        }
        match name {
            // A break beside a marker breaks nothing: the line holds no
            // text yet, and the marker alone would be left on it. In a
            // heading it is a space: a heading is one line of Markdown,
            // and the text after a break would be a paragraph of its own.
            "br" if self.beside() => self.fresh = true,
            "br" if self.heading => self.space(),
            "br" => self.broke(),
            "hr" => {
                self.block();
                // Beside the markers of items, a rule of `-` would make the
                // whole line one rule, and no item.
                let rule = if self.beside() { "***" } else { "---" };
                self.lead();
                self.out.push_str(rule);
                self.block();
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                self.block();
                let level = name
                    .get(1..)
                    .and_then(|level| level.parse().ok())
                    .unwrap_or(1);
                self.lead();
                self.mark(&format!("{} ", "#".repeat(level)));
                self.heading = self.form == Form::Markdown;
            }
            "strong" | "b" => self.open_mark("**"),
            "em" | "i" => self.open_mark("*"),
            "del" | "s" | "strike" => self.open_mark("~~"),
            "code" => self.code = self.code.saturating_add(1),
            "pre" => {
                self.block();
                self.preformatted = 1;
            }
            "ul" | "ol" => {
                // A list follows the line above it straight, but text in
                // it outside its items is a block of its own.
                self.line();
                self.broken = Some(self.out.len());
                let next = (name == "ol").then(|| {
                    element
                        .value("start")
                        .and_then(|start| start.trim().parse().ok())
                        .unwrap_or(1)
                });
                self.lists.push(List {
                    next,
                    last: None,
                    quotes: self.quotes.len(),
                });
            }
            "li" => return Some(self.item()),
            "blockquote" => {
                self.block();
                let indent = match self.form {
                    Form::Markdown => self.depth(0),
                    Form::Text | Form::Line => 0,
                };
                let quote = (!self.linking()).then_some(Quote {
                    start: self.out.len(),
                    indent,
                    beside: self.beside(),
                });
                self.quotes.push(quote);
            }
            "a" => self.link(element.value("href")),
            "img" => {
                if let Some(alt) = element.value("alt") {
                    self.text(alt);
                }
            }
            "td" | "th" => self.text(" "),
            _ if BLOCKS.contains(&name) => self.block(),
            _ => {}
        }
        None
    }

    /// A list item begun, indented past the markers of the items it is in
    /// and bulleted or numbered as its list is.
    fn item(&mut self) -> Item {
        self.line();
        let start = self.out.len();
        // An item is in the list open around it where no other item and no
        // quote is open between them. Any other is a list of its own, which
        // ends with it: a browser shows it as an item all the same.
        let quotes = self.quotes.len();
        let around = self
            .open
            .iter()
            .rev()
            .map(|open| open.name.as_str())
            .find(|name| matches!(*name, "ul" | "ol" | "li"));
        let joined = matches!(around, Some("ul" | "ol"))
            && self.lists.last().is_some_and(|list| list.quotes == quotes);
        // Beside the marker of the item it is in, an item is indented by
        // that marker already. Otherwise it is indented by the markers of
        // the lists around its own, which a list of its own is not yet
        // among.
        let beside = self.beside();
        let indent = if beside {
            0
        } else {
            self.depth(usize::from(joined))
        };
        let list = match self.lists.last_mut() {
            Some(list) if joined => list,
            _ => self.lists.push_mut(List {
                next: None,
                last: None,
                quotes,
            }),
        };
        let mut marker = "- ".to_owned();
        let mut interrupts = false;
        if let Some(next) = list.next.as_mut() {
            let number = (*next).min(LARGEST);
            marker = format!("{number}. ");
            // Only a list numbered from 1 may start on the line after a
            // paragraph's: any other number reads as more of it.
            interrupts = number != 1 && list.last.is_none();
            *next = next.saturating_add(1);
        }
        let before = list.last;
        list.last = Some(marker.len());
        if interrupts
            && !beside
            && self.form == Form::Markdown
            && self.out.ends_with('\n')
            && !self.out.ends_with("\n\n")
        {
            self.out.push('\n');
        }
        let _ = write!(self.out, "{}{marker}", " ".repeat(indent));
        self.fresh = true;
        Item {
            start,
            body: self.out.len(),
            alone: !joined,
            before,
        }
    }

    /// A link to `href` begun, where it leads to the web or mail and is in
    /// no other link; any other is kept as its text alone.
    fn link(&mut self, href: Option<&str>) {
        let target = href
            .map(str::trim)
            .filter(|href| SCHEMES.iter().any(|scheme| href.starts_with(scheme)))
            .filter(|_| !self.linking() && self.form != Form::Line)
            .map(safe_url);
        if target.is_some() && self.form == Form::Markdown {
            self.inline();
            self.out.push('[');
        }
        self.links.push(Link {
            target,
            from: self.out.len(),
        });
    }

    /// The link open ended: its target written after its text, or as its
    /// text where it has none.
    fn unlink(&mut self) {
        let Some(Link {
            target: Some(target),
            from,
        }) = self.links.pop()
        else {
            return;
        };
        let written = self.out.get(from..).unwrap_or_default();
        let text = written.trim().to_owned();
        let spaced = written.ends_with([' ', '\n']);
        let kept = from.saturating_add(written.trim_end().len());
        self.out.truncate(kept);
        if self.form == Form::Markdown {
            if text.is_empty() {
                self.out.push_str(&escaped(&target, false));
            }
            // A reference in a link's target is read as the character it
            // names, so one the target holds is written behind a backslash.
            let _ = write!(self.out, "]({})", unreferenced(&target));
        } else if text.is_empty() {
            self.out.push_str(&target);
        } else if text != target {
            let _ = write!(self.out, " ({target})");
        }
        if spaced {
            self.out.push(' ');
        }
        self.fresh = false;
    }

    fn close(&mut self, name: &str) {
        if self.preformatted > 0 {
            if name == "pre" {
                self.preformatted = self.preformatted.saturating_sub(1);
                if self.preformatted == 0 {
                    self.fenced();
                }
            }
            return;
        }
        match name {
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => self.block(),
            "ul" | "ol" => {
                self.lists.pop();
                self.block();
            }
            "strong" | "b" => self.mark("**"),
            "em" | "i" => self.mark("*"),
            "del" | "s" | "strike" => self.mark("~~"),
            "code" => self.code = self.code.saturating_sub(1),
            "blockquote" => {
                let Some(Some(Quote {
                    start,
                    indent,
                    beside,
                })) = self.quotes.pop()
                else {
                    self.block();
                    return;
                };
                // What the quote holds is trimmed, and nothing before it: an
                // empty quote beside a marker leaves the marker as it was.
                let quoted = self.out.split_off(start.min(self.out.len()));
                let indent = " ".repeat(indent);
                let lines: Vec<String> = quoted
                    .trim_end()
                    .lines()
                    .enumerate()
                    .map(|(index, line)| {
                        let indent = if index == 0 && beside {
                            ""
                        } else {
                            indent.as_str()
                        };
                        if line.is_empty() {
                            format!("{indent}>")
                        } else {
                            format!("{indent}> {line}")
                        }
                    })
                    .collect();
                self.out.push_str(&lines.join("\n"));
                self.block();
            }
            "a" => self.unlink(),
            _ if BLOCKS.contains(&name) => self.block(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests;
