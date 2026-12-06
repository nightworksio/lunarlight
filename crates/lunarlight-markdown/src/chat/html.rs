//! The HTML of a message, for a target that reads HTML beside a plain body.
//!
//! It holds paragraphs, headings, emphasis, strong and struck text, code,
//! lists, quotes, rules, line breaks and links, and no attribute but a
//! link's target, a numbered list's first number and a code block's
//! language: what every reader of HTML in a message keeps. A task is
//! written with the profile's symbols, as the body writes it, rather than
//! as a form's checkbox, which such readers drop.

use std::fmt::Write as _;

use super::escape::{html, neutralised};
use super::events::{End, Event, Tag};
use super::profile::Profile;

/// `events` written as HTML for `profile`.
pub(crate) fn write<'e>(profile: &Profile, events: impl Iterator<Item = &'e Event>) -> String {
    let mut writer = Writer {
        profile,
        out: String::new(),
        open: Vec::new(),
        links: Vec::new(),
    };
    for event in events {
        writer.event(event);
    }
    writer.out.trim_end().to_owned()
}

/// A link open: its target, where its text starts in the output, and its
/// text as it reads, to tell whether it is its target spelled out.
struct Link {
    url: String,
    from: usize,
    plain: String,
}

/// A block open, with what its end is written from.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Open {
    /// A paragraph, written with its tag or, in an item of a tight list,
    /// without.
    Paragraph(bool),
    Heading(u8),
    Quote,
    /// A list, numbered or not.
    List(bool),
    /// An item of a list that is loose or not.
    Item(bool),
    Code,
}

struct Writer<'p> {
    profile: &'p Profile,
    out: String,
    open: Vec<Open>,
    links: Vec<Link>,
}

impl Writer<'_> {
    fn text(&mut self, text: &str) {
        for link in &mut self.links {
            link.plain.push_str(text);
        }
        let shown = html(&neutralised(text, &self.profile.sigils));
        self.out.push_str(&shown);
    }

    fn event(&mut self, event: &Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(end) => self.end(*end),
            Event::Text(text) => self.text(text),
            Event::Code(code) => {
                self.out.push_str("<code>");
                self.text(code);
                self.out.push_str("</code>");
            }
            Event::Break => self.out.push_str("<br />\n"),
            Event::Rule => self.out.push_str("<hr />\n"),
        }
    }

    fn start(&mut self, tag: &Tag) {
        match tag {
            Tag::Paragraph => {
                let tagged = self.open.last() != Some(&Open::Item(false));
                self.open.push(Open::Paragraph(tagged));
                if tagged {
                    self.out.push_str("<p>");
                }
            }
            Tag::Heading(level) => {
                let level = (*level).clamp(1, 6);
                self.open.push(Open::Heading(level));
                let _ = write!(self.out, "<h{level}>");
            }
            Tag::Quote => {
                self.open.push(Open::Quote);
                self.out.push_str("<blockquote>\n");
            }
            Tag::List { start, loose } => {
                self.open.push(Open::List(start.is_some()));
                self.open.push(Open::Item(*loose));
                match start {
                    Some(1) => self.out.push_str("<ol>\n"),
                    Some(start) => {
                        let _ = writeln!(self.out, "<ol start=\"{start}\">");
                    }
                    None => self.out.push_str("<ul>\n"),
                }
            }
            Tag::Item(task) => {
                self.out.push_str("<li>");
                let symbol = match task {
                    Some(true) => Some(self.profile.done.clone()),
                    Some(false) => Some(self.profile.todo.clone()),
                    None => None,
                };
                if let Some(symbol) = symbol {
                    self.text(&format!("{symbol} "));
                }
            }
            Tag::Code(language) => {
                self.open.push(Open::Code);
                if language.is_empty() {
                    self.out.push_str("<pre><code>");
                } else {
                    let label = html(language);
                    let _ = write!(self.out, "<pre><code class=\"language-{label}\">");
                }
            }
            Tag::Emphasis => self.out.push_str("<em>"),
            Tag::Strong => self.out.push_str("<strong>"),
            Tag::Strike => self.out.push_str("<del>"),
            Tag::Link(url) => self.links.push(Link {
                url: url.clone(),
                from: self.out.len(),
                plain: String::new(),
            }),
        }
    }

    fn end(&mut self, end: End) {
        match end {
            End::Paragraph | End::Heading | End::Quote | End::Code => {
                let closed = match self.open.pop() {
                    Some(Open::Paragraph(false)) => String::new(),
                    Some(Open::Heading(level)) => format!("</h{level}>"),
                    Some(Open::Quote) => "</blockquote>".to_owned(),
                    Some(Open::Code) => "</code></pre>".to_owned(),
                    _ => "</p>".to_owned(),
                };
                let _ = writeln!(self.out, "{closed}");
            }
            End::List => {
                self.open.pop();
                let numbered = self.open.pop() == Some(Open::List(true));
                self.out
                    .push_str(if numbered { "</ol>\n" } else { "</ul>\n" });
            }
            End::Item => {
                if self.out.ends_with('\n') {
                    self.out.pop();
                }
                self.out.push_str("</li>\n");
            }
            End::Emphasis => self.out.push_str("</em>"),
            End::Strong => self.out.push_str("</strong>"),
            End::Strike => self.out.push_str("</del>"),
            End::Link => self.close_link(),
        }
    }

    fn close_link(&mut self) {
        // Every link's end follows its start, so there is one to close.
        if let Some(link) = self.links.pop() {
            let text = self.out.split_off(link.from.min(self.out.len()));
            let bare = link.plain.is_empty() || link.plain == link.url;
            let shown = html(&neutralised(&link.url, &self.profile.sigils));
            let anchor = format!("<a href=\"{}\">{shown}</a>", html(&link.url));
            if bare {
                self.out.push_str(&anchor);
            } else {
                let _ = write!(self.out, "{text} ({anchor})");
            }
        }
    }
}
