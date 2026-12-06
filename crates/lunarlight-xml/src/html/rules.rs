//! Where HTML ends an element: the rules of WHATWG's tree construction that
//! end elements, taken from "The rules for parsing tokens in HTML content"
//! and "in foreign content".
//!
//! A browser keeps an insertion mode as it builds its tree. Here the mode is
//! found from the elements open, as WHATWG resets it: the innermost cell,
//! row, table section, caption, column group, table, `select` or `head`
//! decides it, and otherwise the rules of the body apply. A rule that would
//! move a part or make one up is left out, and the tag stays where it is
//! written.

use crate::html::lex::Tag;
use crate::html::names::{self, Name, Space};
use crate::html::tree::{Html, Open};

/// What a start tag does, once the elements it ends are closed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    /// It opens an element in the namespace.
    Open(Space),
    /// It opens an HTML element that its own tag closes: a `form` in a
    /// table, which a browser closes at once.
    Closed,
    /// It is passed over.
    Stray,
}

/// How far a search for an open element looks before it stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scope {
    /// To the nearest cell, caption, table, `html`, `template`, `applet`,
    /// `object` or `marquee`, or an SVG or `MathML` element whose content is
    /// read as HTML.
    Default,
    /// As far as [`Scope::Default`], or the nearest `ol` or `ul`.
    ListItem,
    /// As far as [`Scope::Default`], or the nearest `button`.
    Button,
    /// To the nearest `table`, `html` or `template`.
    Table,
}

/// The insertion mode the elements open put a browser in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Body,
    Head,
    Table,
    Section,
    Row,
    Cell,
    Caption,
    Columns,
    Select,
}

/// What a rule does with a start tag.
enum Step {
    Give(Outcome),
    /// It has closed an element, and the tag is placed again.
    Again,
    /// The rules of the body place it.
    Body,
}

const HTML: Outcome = Outcome::Open(Space::Html);

const TABLE: &[&str] = &["table", "template", "html"];
const SECTION: &[&str] = &["tbody", "thead", "tfoot", "template", "html"];
const ROW: &[&str] = &["tr", "template", "html"];

impl<'t> Html<'t> {
    /// Closes what the start tag `tag` of `name` ends, and says what it
    /// does then. Every rule that places a tag again has closed at least
    /// one element first, so the loop ends.
    pub(super) fn place(&mut self, name: Name, tag: &Tag<'t>) -> Outcome {
        let at = tag.outer.start;
        if self.foreign(name) {
            let styled = tag.attributes.iter().any(|attribute| {
                ["color", "face", "size"]
                    .iter()
                    .any(|styling| attribute.name.eq_ignore_ascii_case(styling))
            });
            if !names::breaks_out(name, styled) {
                let space = self.open.last().map_or(Space::Html, |open| open.space);
                return Outcome::Open(space);
            }
            self.break_out(at);
        }
        loop {
            let step = match self.mode() {
                Mode::Head if !names::is_head_content(name) => {
                    self.close_last(|open| open.is("head"), at);
                    Step::Again
                }
                Mode::Columns if !matches!(name.as_str(), "col" | "template") => {
                    self.close_last(|open| open.is("colgroup"), at);
                    Step::Again
                }
                Mode::Caption if names::is_table_part(name) => {
                    self.close_scoped(|open| open.is("caption"), at)
                }
                Mode::Cell if names::is_table_part(name) => {
                    self.close_scoped(|open| open.is("td") || open.is("th"), at)
                }
                Mode::Row => self.in_row(name, at),
                Mode::Section => self.in_section(name, at),
                Mode::Table => self.in_table(name, at),
                Mode::Select => self.in_select(name, at),
                Mode::Body | Mode::Head | Mode::Columns | Mode::Caption | Mode::Cell => Step::Body,
            };
            match step {
                Step::Give(outcome) => return outcome,
                Step::Again => {}
                Step::Body => return self.in_body(name, at),
            }
        }
    }

    /// Whether a start tag of `name` is placed by the rules of SVG and
    /// `MathML` rather than HTML's.
    fn foreign(&self, name: Name) -> bool {
        let Some(current) = self.open.last() else {
            return false;
        };
        match current.space {
            Space::Html => false,
            Space::Math if names::is_math_text(current.name) => {
                matches!(name.as_str(), "mglyph" | "malignmark")
            }
            Space::Math if current.name.as_str() == "annotation-xml" && name.as_str() == "svg" => {
                false
            }
            Space::Svg | Space::Math => !current.integrates(),
        }
    }

    /// Closes the SVG or `MathML` open, to the nearest element in which HTML
    /// is read.
    fn break_out(&mut self, at: usize) {
        while let Some(current) = self.open.last() {
            let reads_html = current.space == Space::Html
                || current.integrates()
                || (current.space == Space::Math && names::is_math_text(current.name));
            if reads_html {
                break;
            }
            self.pop(at);
        }
    }

    fn mode(&self) -> Mode {
        for open in self.open.iter().rev() {
            if open.space != Space::Html {
                continue;
            }
            let mode = match open.name.as_str() {
                "select" => Mode::Select,
                "td" | "th" => Mode::Cell,
                "tr" => Mode::Row,
                "tbody" | "thead" | "tfoot" => Mode::Section,
                "caption" => Mode::Caption,
                "colgroup" => Mode::Columns,
                "table" => Mode::Table,
                "head" => Mode::Head,
                "template" | "body" | "html" => Mode::Body,
                _ => continue,
            };
            return mode;
        }
        Mode::Body
    }

    fn in_row(&mut self, name: Name, at: usize) -> Step {
        match name.as_str() {
            "td" | "th" => {
                self.clear_to(ROW, at);
                Step::Give(HTML)
            }
            "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" | "tr" => {
                self.close_scoped(|open| open.is("tr"), at)
            }
            _ => self.in_table(name, at),
        }
    }

    fn in_section(&mut self, name: Name, at: usize) -> Step {
        match name.as_str() {
            "tr" | "td" | "th" => {
                self.clear_to(SECTION, at);
                Step::Give(HTML)
            }
            "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" => self.close_scoped(
                |open| open.space == Space::Html && names::is_section(open.name),
                at,
            ),
            _ => self.in_table(name, at),
        }
    }

    fn in_table(&mut self, name: Name, at: usize) -> Step {
        match name.as_str() {
            _ if names::is_table_part(name) => {
                self.clear_to(TABLE, at);
                Step::Give(HTML)
            }
            "table" => self.close_scoped(|open| open.is("table"), at),
            "form" if self.form_open() => Step::Give(Outcome::Stray),
            "form" => Step::Give(Outcome::Closed),
            _ => Step::Body,
        }
    }

    fn in_select(&mut self, name: Name, at: usize) -> Step {
        match name.as_str() {
            "option" | "optgroup" | "hr" => {
                self.close_current("option", at);
                if name.as_str() != "option" {
                    self.close_current("optgroup", at);
                }
                Step::Give(HTML)
            }
            "select" => {
                self.close_last(|open| open.is("select"), at);
                Step::Give(Outcome::Stray)
            }
            "input" | "keygen" | "textarea" | "table" => {
                self.close_last(|open| open.is("select"), at);
                Step::Again
            }
            _ if names::is_table_part(name) => {
                self.close_last(|open| open.is("select"), at);
                Step::Again
            }
            _ => Step::Body,
        }
    }

    fn in_body(&mut self, name: Name, at: usize) -> Outcome {
        match name.as_str() {
            "html" if !self.open.is_empty() => return Outcome::Stray,
            "head" if self.head || self.open.iter().any(|open| !open.is("html")) => {
                return Outcome::Stray;
            }
            "head" => self.head = true,
            "body" if self.open.iter().any(|open| open.is("body")) => return Outcome::Stray,
            "form" if self.form_open() => return Outcome::Stray,
            "form" | "hr" | "xmp" | "plaintext" => self.close_p(at),
            "li" => {
                self.close_item(|open| open.is("li"), at);
                self.close_p(at);
            }
            "dd" | "dt" => {
                self.close_item(|open| open.is("dd") || open.is("dt"), at);
                self.close_p(at);
            }
            "button" | "a" | "nobr" => {
                if let Some(index) = self.scope(|open| open.name == name, Scope::Default) {
                    self.pop_until(index, at, None);
                }
            }
            "table" if self.quirks != Some(true) => self.close_p(at),
            "option" | "optgroup" => self.close_current("option", at),
            "rb" | "rtc" | "rp" | "rt" => {
                if self.scope(|open| open.is("ruby"), Scope::Default).is_some() {
                    let except = matches!(name.as_str(), "rp" | "rt").then_some("rtc");
                    self.implied(at, except);
                }
            }
            "svg" => return Outcome::Open(Space::Svg),
            "math" => return Outcome::Open(Space::Math),
            _ if names::is_heading(name) => {
                self.close_p(at);
                if self
                    .open
                    .last()
                    .is_some_and(|open| open.space == Space::Html && names::is_heading(open.name))
                {
                    self.pop(at);
                }
            }
            _ if names::closes_p(name) => self.close_p(at),
            _ => {}
        }
        HTML
    }

    /// Whether a `form` is open outside a `template`, in which a second is
    /// passed over.
    fn form_open(&self) -> bool {
        self.open.iter().any(|open| open.is("form"))
            && !self.open.iter().any(|open| open.is("template"))
    }

    /// Closes an open `p`, where one is in button scope.
    fn close_p(&mut self, at: usize) {
        if let Some(index) = self.scope(|open| open.is("p"), Scope::Button) {
            self.pop_until(index, at, None);
        }
    }

    /// Closes the innermost list item `item` accepts, unless a special
    /// element other than `address`, `div` or `p` stands in the way.
    fn close_item(&mut self, item: impl Fn(&Open<'t>) -> bool, at: usize) {
        let found = self.open.iter().rposition(|open| {
            item(open)
                || (names::is_special(open.name, open.space)
                    && !(open.is("address") || open.is("div") || open.is("p")))
        });
        if let Some(index) = found
            && self.open.get(index).is_some_and(item)
        {
            self.pop_until(index, at, None);
        }
    }

    /// Closes the innermost element `target` accepts, where it is in table
    /// scope, and places the tag again; otherwise the tag is passed over.
    fn close_scoped(&mut self, target: impl Fn(&Open<'t>) -> bool, at: usize) -> Step {
        match self.scope(target, Scope::Table) {
            Some(index) => {
                self.pop_until(index, at, None);
                Step::Again
            }
            None => Step::Give(Outcome::Stray),
        }
    }

    /// Closes the innermost element `target` accepts, which the mode says
    /// is open.
    fn close_last(&mut self, target: impl Fn(&Open<'t>) -> bool, at: usize) {
        if let Some(index) = self.open.iter().rposition(target) {
            self.pop_until(index, at, None);
        }
    }

    /// Closes the innermost element, where it is the HTML element `name`.
    fn close_current(&mut self, name: &str, at: usize) {
        if self.open.last().is_some_and(|open| open.is(name)) {
            self.pop(at);
        }
    }

    /// Closes elements until the innermost is one of `names`.
    fn clear_to(&mut self, names: &[&str], at: usize) {
        while self
            .open
            .last()
            .is_some_and(|open| !names.iter().any(|name| open.is(name)))
        {
            self.pop(at);
        }
    }

    /// Closes the elements whose end tags may be left out, from the
    /// innermost out, but for one named `except`.
    fn implied(&mut self, at: usize, except: Option<&str>) {
        while self.open.last().is_some_and(|open| {
            open.space == Space::Html
                && names::is_implied(open.name)
                && Some(open.name.as_str()) != except
        }) {
            self.pop(at);
        }
    }

    /// Where the innermost element `target` accepts is open, if it is in
    /// `scope`. Only an HTML element is looked for.
    pub(super) fn scope(&self, target: impl Fn(&Open<'t>) -> bool, scope: Scope) -> Option<usize> {
        for (index, open) in self.open.iter().enumerate().rev() {
            if open.space == Space::Html && target(open) {
                return Some(index);
            }
            let bounded = match scope {
                Scope::Table => TABLE.iter().any(|name| open.is(name)),
                Scope::Default => names::is_boundary(open.name, open.space),
                Scope::ListItem => {
                    names::is_boundary(open.name, open.space) || open.is("ol") || open.is("ul")
                }
                Scope::Button => names::is_boundary(open.name, open.space) || open.is("button"),
            };
            if bounded {
                return None;
            }
        }
        None
    }

    /// Where the element an end tag of `name`, written `written`, closes is
    /// open, or `None` where it closes none and is passed over.
    pub(super) fn close(&mut self, name: Name, written: &str, at: usize) -> Option<usize> {
        if self
            .open
            .last()
            .is_some_and(|open| open.space != Space::Html)
        {
            if matches!(name.as_str(), "br" | "p") {
                self.break_out(at);
            } else {
                // An end tag in SVG or MathML closes the nearest element of
                // its name, as far as the nearest HTML element; past that,
                // HTML's rules decide.
                for (index, open) in self.open.iter().enumerate().rev() {
                    if open.written.eq_ignore_ascii_case(written) {
                        return Some(index);
                    }
                    let previous = index.checked_sub(1).and_then(|below| self.open.get(below));
                    match previous {
                        None => return None,
                        Some(previous) if previous.space == Space::Html => break,
                        Some(_) => {}
                    }
                }
            }
        }
        let same = |open: &Open<'t>| open.name == name;
        match name.as_str() {
            "p" => self.scope(same, Scope::Button),
            "li" => self.scope(same, Scope::ListItem),
            "head" | "colgroup" => self
                .open
                .len()
                .checked_sub(1)
                .filter(|_| self.open.last().is_some_and(|open| open.is(name.as_str()))),
            "template" => self.open.iter().rposition(|open| open.is("template")),
            "br" => None,
            _ if names::is_table_part(name) || name.as_str() == "table" => {
                self.scope(same, Scope::Table)
            }
            _ if names::is_heading(name) => {
                self.scope(|open| names::is_heading(open.name), Scope::Default)
            }
            _ if names::ends_in_scope(name) => self.scope(same, Scope::Default),
            _ => self.any_other(written),
        }
    }

    /// Where the element an end tag WHATWG has no rule of its own for
    /// closes: the innermost HTML element of its name, unless a special
    /// element stands in the way.
    fn any_other(&self, written: &str) -> Option<usize> {
        for (index, open) in self.open.iter().enumerate().rev() {
            if open.space == Space::Html && open.written.eq_ignore_ascii_case(written) {
                return Some(index);
            }
            if names::is_special(open.name, open.space) {
                return None;
            }
        }
        None
    }
}
