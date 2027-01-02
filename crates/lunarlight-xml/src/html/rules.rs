//! Where HTML ends an element: the rules of WHATWG's tree construction that
//! end elements, taken from "The rules for parsing tokens in HTML content"
//! and "in foreign content".
//!
//! A browser keeps an insertion mode as it builds its tree. Here the mode is
//! the one WHATWG resets it to from the elements open: the innermost cell,
//! row, table section, caption, column group, table, `select` or `head`
//! decides it, and otherwise the rules of the body apply. A rule that would
//! move a part or make one up is left out, and the tag stays where it is
//! written.
//!
//! Every search of the elements open is a lookup of what they keep as each
//! opens and closes (`open`), so no tag costs the depth: a loop here closes
//! an element each time round, and an element closes once.

use crate::html::lex::Tag;
use crate::html::names::{self, Name, Space};
use crate::html::tree::Html;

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Mode {
    #[default]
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

impl Mode {
    /// The mode the HTML element `name` puts a browser in while it is the
    /// innermost that sets one, or nothing where it sets none.
    pub(super) fn of(name: Name) -> Option<Self> {
        Some(match name.as_str() {
            "select" => Self::Select,
            "td" | "th" => Self::Cell,
            "tr" => Self::Row,
            "tbody" | "thead" | "tfoot" => Self::Section,
            "caption" => Self::Caption,
            "colgroup" => Self::Columns,
            "table" => Self::Table,
            "head" => Self::Head,
            "template" | "body" | "html" => Self::Body,
            _ => return None,
        })
    }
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

/// The elements past which a table's scope does not look.
const TABLE: &[&str] = &["table", "template", "html"];
const SECTION: &[&str] = &["tbody", "thead", "tfoot", "template", "html"];
/// The table sections, which a new one closes.
const SECTIONS: &[&str] = &["tbody", "thead", "tfoot"];
/// The headings, of which an end tag closes any.
const HEADINGS: &[&str] = &["h1", "h2", "h3", "h4", "h5", "h6"];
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
            let step = match self.open.mode() {
                Mode::Head if !names::is_head_content(name) => {
                    self.close_last("head", at);
                    Step::Again
                }
                Mode::Columns if !matches!(name.as_str(), "col" | "template") => {
                    self.close_last("colgroup", at);
                    Step::Again
                }
                Mode::Caption if names::is_table_part(name) => self.close_scoped(&["caption"], at),
                Mode::Cell if names::is_table_part(name) => self.close_scoped(&["td", "th"], at),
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

    fn in_row(&mut self, name: Name, at: usize) -> Step {
        match name.as_str() {
            "td" | "th" => {
                self.clear_to(ROW, at);
                Step::Give(HTML)
            }
            "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" | "tr" => {
                self.close_scoped(&["tr"], at)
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
            // The search looks for HTML elements alone.
            "caption" | "col" | "colgroup" | "tbody" | "tfoot" | "thead" => {
                self.close_scoped(SECTIONS, at)
            }
            _ => self.in_table(name, at),
        }
    }

    fn in_table(&mut self, name: Name, at: usize) -> Step {
        match name.as_str() {
            _ if names::is_table_part(name) => {
                self.clear_to(TABLE, at);
                Step::Give(HTML)
            }
            "table" => self.close_scoped(&["table"], at),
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
                self.close_last("select", at);
                Step::Give(Outcome::Stray)
            }
            "input" | "keygen" | "textarea" | "table" => {
                self.close_last("select", at);
                Step::Again
            }
            _ if names::is_table_part(name) => {
                self.close_last("select", at);
                Step::Again
            }
            _ => Step::Body,
        }
    }

    fn in_body(&mut self, name: Name, at: usize) -> Outcome {
        match name.as_str() {
            "html" if !self.open.is_empty() => return Outcome::Stray,
            // An `html` opens only where nothing is open, so where the
            // innermost element is one, it is the only one.
            "head" if self.head || self.open.last().is_some_and(|open| !open.is("html")) => {
                return Outcome::Stray;
            }
            "head" => self.head = true,
            "body" if self.open.named(Space::Html, "body").is_some() => return Outcome::Stray,
            "form" if self.form_open() => return Outcome::Stray,
            "form" | "hr" | "xmp" | "plaintext" => self.close_p(at),
            "li" => {
                self.close_item(&["li"], at);
                self.close_p(at);
            }
            "dd" | "dt" => {
                self.close_item(&["dd", "dt"], at);
                self.close_p(at);
            }
            "button" | "a" | "nobr" => {
                if let Some(index) = self.scope(&[name.as_str()], Scope::Default) {
                    self.pop_until(index, at, None);
                }
            }
            "table" if self.quirks != Some(true) => self.close_p(at),
            "option" | "optgroup" => self.close_current("option", at),
            "rb" | "rtc" | "rp" | "rt" => {
                if self.scope(&["ruby"], Scope::Default).is_some() {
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
        self.open.named(Space::Html, "form").is_some()
            && self.open.named(Space::Html, "template").is_none()
    }

    /// Closes an open `p`, where one is in button scope.
    fn close_p(&mut self, at: usize) {
        if let Some(index) = self.scope(&["p"], Scope::Button) {
            self.pop_until(index, at, None);
        }
    }

    /// Closes the innermost list item of `items`, unless a special element
    /// other than `address`, `div` or `p` stands in the way. A list item is
    /// such an element itself, so the innermost such is it or one inside
    /// it, and it is closed where it is the innermost.
    fn close_item(&mut self, items: &[&str], at: usize) {
        if let Some(index) = self.open.any_named(items)
            && self.open.item() == Some(index)
        {
            self.pop_until(index, at, None);
        }
    }

    /// Closes the innermost HTML element of `names`, where it is in table
    /// scope, and places the tag again; otherwise the tag is passed over.
    fn close_scoped(&mut self, names: &[&str], at: usize) -> Step {
        match self.scope(names, Scope::Table) {
            Some(index) => {
                self.pop_until(index, at, None);
                Step::Again
            }
            None => Step::Give(Outcome::Stray),
        }
    }

    /// Closes the innermost HTML element `name`, which the mode says is
    /// open.
    fn close_last(&mut self, name: &str, at: usize) {
        if let Some(index) = self.open.named(Space::Html, name) {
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

    /// Where the innermost HTML element of `names` is open, if it is in
    /// `scope`: if no element that bounds the scope is open inside it. An
    /// element that is both is in scope, as the search meets it first.
    pub(super) fn scope(&self, names: &[&str], scope: Scope) -> Option<usize> {
        let index = self.open.any_named(names)?;
        let bound = match scope {
            Scope::Table => self.open.any_named(TABLE),
            Scope::Default => self.open.boundary(),
            Scope::ListItem => self.open.boundary().max(self.open.any_named(&["ol", "ul"])),
            Scope::Button => self.open.boundary().max(self.open.any_named(&["button"])),
        };
        (bound <= Some(index)).then_some(index)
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
                // HTML's rules decide, which with no HTML element open find
                // none, so the tag is passed over.
                if let Some(index) = self.open.foreign(written) {
                    return Some(index);
                }
            }
        }
        let same = &[name.as_str()];
        // A `head` holds nothing open but an element that is special, a
        // `colgroup` nothing but a `template`, and a `br` is void, so the
        // arms below close each as WHATWG's rules of their own do.
        match name.as_str() {
            "p" => self.scope(same, Scope::Button),
            "li" => self.scope(same, Scope::ListItem),
            "template" => self.open.named(Space::Html, "template"),
            _ if names::is_table_part(name) || name.as_str() == "table" => {
                self.scope(same, Scope::Table)
            }
            _ if names::is_heading(name) => self.scope(HEADINGS, Scope::Default),
            _ if names::ends_in_scope(name) => self.scope(same, Scope::Default),
            _ => self.any_other(written),
        }
    }

    /// Where the element an end tag WHATWG has no rule of its own for
    /// closes: the innermost HTML element of its name, unless a special
    /// element stands in the way.
    fn any_other(&self, written: &str) -> Option<usize> {
        let index = self.open.named(Space::Html, written)?;
        (self.open.special() <= Some(index)).then_some(index)
    }
}
