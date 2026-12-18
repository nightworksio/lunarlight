//! The body of a message: the steps of a document written in a target's
//! markup.

use super::escape::{backslashed, entities, neutralised, unfenced, unmarked, unreferenced};
use super::events::{End, Event, Tag};
use super::profile::{Escape, Fences, Heading, Links, Profile};

/// `events` written as `profile` writes a body.
pub(crate) fn write<'e>(profile: &Profile, events: impl Iterator<Item = &'e Event>) -> String {
    let mut writer = Writer {
        profile,
        root: String::new(),
        buffers: Vec::new(),
        lists: Vec::new(),
        links: Vec::new(),
        code: false,
        spaced: false,
        held: None,
    };
    for event in events {
        writer.event(event);
    }
    writer.flush();
    writer.root.trim().to_owned()
}

/// Text read but not yet written: the text or the inline code of steps in
/// a row, written as one, so that a run cut into several steps is escaped
/// as the run it is.
enum Held {
    Text(String),
    Code(String),
}

struct Writer<'p> {
    profile: &'p Profile<'p>,
    root: String,
    /// What a quote or a link holds, written into its own buffer and put
    /// in place when it ends.
    buffers: Vec<String>,
    /// The lists open, each with the number of its next item where it is
    /// numbered.
    lists: Vec<Option<u64>>,
    /// The target of each link open.
    links: Vec<String>,
    /// Whether a code block is open.
    code: bool,
    /// Whether what is written next is kept apart from what was by a space.
    spaced: bool,
    held: Option<Held>,
}

impl Writer<'_> {
    fn out(&mut self) -> &mut String {
        match self.buffers.last_mut() {
            Some(buffer) => buffer,
            None => &mut self.root,
        }
    }

    fn push(&mut self, text: &str) {
        if std::mem::take(&mut self.spaced) && !text.starts_with(char::is_whitespace) {
            self.out().push(' ');
        }
        self.out().push_str(text);
    }

    fn line(&mut self) {
        self.spaced = false;
        let out = self.out();
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
    }

    fn block(&mut self) {
        self.line();
        if self.lists.is_empty() {
            let out = self.out();
            if !out.is_empty() && !out.ends_with("\n\n") {
                out.push('\n');
            }
        }
    }

    fn flush(&mut self) {
        match self.held.take() {
            Some(Held::Text(text)) => {
                let text = self.escape(&text);
                self.push(&text);
            }
            Some(Held::Code(code)) => self.inline_code(&code),
            None => {}
        }
    }

    fn event(&mut self, event: &Event) {
        match (event, &mut self.held) {
            (Event::Text(text), Some(Held::Text(held)))
            | (Event::Code(text), Some(Held::Code(held))) => {
                held.push_str(text);
                return;
            }
            _ => self.flush(),
        }
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(end) => self.end(*end),
            Event::Text(text) => self.held = Some(Held::Text(text.clone())),
            Event::Code(code) => self.held = Some(Held::Code(code.clone())),
            Event::Break => self.push("\n"),
            Event::Rule => {
                self.block();
                let rule = self.profile.rule;
                self.push(rule);
                self.block();
            }
        }
    }

    fn mark(&mut self, mark: Option<&str>) {
        if let Some(mark) = mark {
            self.push(mark);
        }
    }

    fn start(&mut self, tag: &Tag) {
        let profile = self.profile;
        match tag {
            Tag::Paragraph => {}
            Tag::Heading(level) => {
                self.block();
                match profile.heading {
                    Heading::Hashes(most) => {
                        let depth = (*level).min(most);
                        if depth > 0 {
                            self.push(&format!("{} ", "#".repeat(usize::from(depth))));
                        }
                    }
                    Heading::Wrapped(mark) => self.push(mark),
                    Heading::Bare => {}
                }
            }
            Tag::Quote => {
                self.block();
                self.buffers.push(String::new());
            }
            Tag::Code(language) => {
                self.block();
                self.code = true;
                let language = match profile.fences {
                    Fences::Labelled => language.as_str(),
                    Fences::Bare | Fences::None => "",
                };
                if profile.fences != Fences::None {
                    self.push(&format!("```{language}\n"));
                }
            }
            Tag::List { start, .. } => {
                if self.lists.is_empty() {
                    self.block();
                } else {
                    self.line();
                }
                self.lists.push(*start);
            }
            Tag::Item(task) => {
                self.line();
                let depth = self.lists.len().saturating_sub(1);
                let marker = match self.lists.last_mut() {
                    Some(Some(number)) => {
                        let marker = format!("{number}. ");
                        *number = number.saturating_add(1);
                        marker
                    }
                    _ => profile.bullet.to_owned(),
                };
                self.push(&format!("{}{marker}", "  ".repeat(depth)));
                match task {
                    Some(true) => self.push(&format!("{} ", profile.done)),
                    Some(false) => self.push(&format!("{} ", profile.todo)),
                    None => {}
                }
            }
            Tag::Emphasis => self.mark(profile.marks.emphasis),
            Tag::Strong => self.mark(profile.marks.strong),
            Tag::Strike => self.mark(profile.marks.strike),
            Tag::Link(url) => {
                self.links.push(url.clone());
                self.buffers.push(String::new());
            }
        }
    }

    fn end(&mut self, end: End) {
        let profile = self.profile;
        match end {
            End::Paragraph => self.block(),
            End::Heading => {
                if let Heading::Wrapped(mark) = profile.heading {
                    self.push(mark);
                }
                self.block();
            }
            End::Quote => {
                let quoted = self.buffers.pop().unwrap_or_default();
                let quoted: Vec<String> = quoted
                    .trim_end()
                    .lines()
                    .map(|line| format!("> {line}").trim_end().to_owned())
                    .collect();
                self.push(&quoted.join("\n"));
                self.block();
            }
            End::Code => {
                self.code = false;
                self.line();
                if profile.fences != Fences::None {
                    self.push("```");
                }
                self.block();
            }
            End::List => {
                self.lists.pop();
                self.block();
            }
            End::Item => {}
            End::Emphasis => self.mark(profile.marks.emphasis),
            End::Strong => self.mark(profile.marks.strong),
            End::Strike => self.mark(profile.marks.strike),
            End::Link => self.close_link(),
        }
    }

    fn inline_code(&mut self, code: &str) {
        let profile = self.profile;
        let code = neutralised(code, profile.sigils);
        match profile.escape {
            Escape::Neutral => self.push(&code),
            Escape::Entities if code.contains('`') => self.push(&entities(&code)),
            Escape::Entities => self.push(&format!("`{}`", entities(&code))),
            Escape::Backslash if profile.fences == Fences::None => {
                self.push(&backslashed(&code, &[]));
            }
            Escape::Backslash => {
                let code = unfenced(&code);
                let fence = if code.contains('`') { "``" } else { "`" };
                let pad = if code.starts_with('`') || code.ends_with('`') {
                    " "
                } else {
                    ""
                };
                self.push(&format!("{fence}{pad}{code}{pad}{fence}"));
            }
        }
    }

    fn close_link(&mut self) {
        let text = self.buffers.pop().unwrap_or_default();
        let url = self.links.pop().unwrap_or_default();
        let bare = text.is_empty() || text == self.escape(&url);
        let shown = self.shown(&url);
        let url = self.target(&url);
        let link = match self.profile.links {
            Links::Piped | Links::Bracketed if bare => format!("<{url}>"),
            Links::Piped => format!("<{url}|{}>", text.replace('\n', " ")),
            Links::Bracketed => format!("{text} (<{url}>)"),
            Links::Spelled if bare => url,
            Links::Spelled => format!("{text} ({url})"),
            Links::Shown if bare => format!("[{shown}]({url})"),
            Links::Shown => format!("{text} ([{shown}]({url}))"),
        };
        self.push(&link);
        self.spaced = bare && self.profile.links == Links::Spelled;
    }

    /// `url` as the profile writes a link's target, so that its reader
    /// follows the link to `url` itself. A target that reads entities reads
    /// them in a link too, so there its `&` is one. A Markdown dialect reads
    /// a character reference in a link's target and its text, which a link
    /// under its own target and a target spelled out are, but not in angle
    /// brackets, where it reads no escape either.
    fn target(&self, url: &str) -> String {
        match (self.profile.escape, self.profile.links) {
            (Escape::Entities, _) => entities(url),
            (Escape::Backslash, Links::Shown | Links::Spelled) => unreferenced(url),
            (Escape::Backslash, Links::Bracketed | Links::Piped) | (Escape::Neutral, _) => {
                url.to_owned()
            }
        }
    }

    /// `url` as the profile writes it for the text of a link shown under
    /// its own target, so that what the reader sees is where the link
    /// leads. A Markdown dialect reads emphasis, struck text and character
    /// references in a link's text, so there every mark is behind a
    /// backslash, and the text reads as the target does. Its sigils are
    /// left whole, as they are in the target: a break would show another
    /// address than the one the link opens.
    ///
    /// A profile that keeps targets as written shows the target as it is
    /// written between the parentheses, a backslash before each mark alone:
    /// a percent-encoded target holds nothing else that the text could read.
    fn shown(&self, url: &str) -> String {
        match self.profile.escape {
            Escape::Backslash if self.profile.as_written => unmarked(&self.target(url)),
            Escape::Backslash => backslashed(url, &[]),
            Escape::Entities | Escape::Neutral => self.target(url),
        }
    }

    fn escape(&self, text: &str) -> String {
        let profile = self.profile;
        let sigils = profile.sigils;
        match profile.escape {
            Escape::Entities if self.code => entities(&unfenced(&neutralised(text, sigils))),
            Escape::Entities => entities(&neutralised(text, sigils)),
            Escape::Backslash if self.code && profile.fences != Fences::None => {
                unfenced(&neutralised(text, sigils))
            }
            Escape::Backslash => backslashed(text, sigils),
            Escape::Neutral => neutralised(text, sigils),
        }
    }
}
