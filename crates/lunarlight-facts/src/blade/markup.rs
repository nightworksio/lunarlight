//! The HTML of a template, around and between Blade's own syntax.
//!
//! An element is read as a component is, and its closing tag is nothing. A
//! comment of HTML is a comment, and what a comment, a script or a style
//! sheet holds is no text, though Blade's syntax in it is read: Blade
//! compiles an echo wherever it stands.

use super::Reader;
use crate::markup;
use crate::{CommentKind, Reason};

impl Reader<'_> {
    /// Reads a comment of HTML at `at`, and answers where to go on: into
    /// it, for Blade's syntax. One that is never closed runs to the end of
    /// the template, as a browser reads it.
    pub(super) fn markup_comment(&mut self, at: usize) -> usize {
        self.shown(at);
        // `<!-->` is one already.
        let end = self
            .find(at.saturating_add(2), "-->")
            .map_or(self.source.len(), |close| close.saturating_add(3));
        let place = self.template.locate(at..end);
        let whole = place.text(self.template.original()).unwrap_or_default();
        self.facts
            .comment(CommentKind::Markup, whole, ("<!--", "-->"), place);
        self.hidden = at..end;
        self.resume(at);
        at.saturating_add(4)
    }

    /// Reads `<!DOCTYPE …>` or another declaration at `at`, which is
    /// nothing.
    pub(super) fn declaration(&mut self, at: usize) -> usize {
        self.shown(at);
        let end = self
            .find(at, ">")
            .map_or(self.source.len(), |end| end.saturating_add(1));
        self.resume(end)
    }

    /// Reads a closing tag at `at`, which is nothing, and whose first
    /// `opening` bytes are those an error points at where it is never
    /// closed.
    pub(super) fn closing_tag(&mut self, at: usize, opening: usize) -> usize {
        self.shown(at);
        let end = match self.find(at, ">") {
            Some(end) => end.saturating_add(1),
            None => self.unclosed(at..at.saturating_add(opening), Reason::UnclosedTag),
        };
        self.resume(end)
    }

    /// Hides what the element `name`, whose opening tag ends at `end`,
    /// holds up to its closing tag, where it is a script or a style sheet.
    pub(super) fn raw(&mut self, name: &str, end: usize) {
        if let Some(close) = markup::raw(self.source, name, end) {
            self.hidden = end..close;
        }
    }
}
