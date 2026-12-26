//! A template without its comments, as Blade reads it.
//!
//! Blade takes `{{-- … --}}` out before it reads anything else, so one may
//! stand anywhere: between two attributes, in an echo, in the arguments of a
//! directive, in a string. The reader is given the text that is left, and
//! what it finds there is taken back to the template here.

use std::borrow::Cow;
use std::ops::Range;

use crate::location::next;
use crate::{CommentKind, Facts, Lines, Location};

/// What opens a comment, and what closes one.
const COMMENT: (&str, &str) = ("{{--", "--}}");

/// The blocks whose text Blade sets aside before it takes the comments out:
/// the name of the directive that opens one, and what closes it.
const BLOCKS: [(&str, &str); 2] = [("verbatim", "@endverbatim"), ("php", "@endphp")];

/// A template, and its text without comments.
pub(super) struct Template<'source> {
    source: &'source str,
    text: Cow<'source, str>,
    lines: Lines<'source>,
    /// The comments that were taken out, in order.
    cuts: Vec<Cut>,
    /// Where each of them is in the template.
    comments: Vec<Range<usize>>,
}

/// A comment that was taken out.
struct Cut {
    /// Where it was, in the text without comments.
    at: usize,
    /// How long it and those before it were.
    taken: usize,
}

impl<'source> Template<'source> {
    /// Takes the comments out of `source`. One that is never closed is none
    /// to Blade, and stays.
    pub(super) fn of(source: &'source str) -> Self {
        let mut text = String::new();
        let mut cuts = Vec::new();
        let mut comments = Vec::new();
        let mut taken = 0_usize;
        let mut kept = 0;
        // Where the last of what closes each is. A search from before it
        // finds one, so what is never closed is not searched for.
        let last = source.rfind(COMMENT.1);
        let ends = BLOCKS.map(|(name, close)| (name, close, source.rfind(close)));
        let mut at = 0;
        while let Some(mark) = source
            .get(at..)
            .and_then(|rest| rest.find(['{', '@']))
            .map(|mark| at.saturating_add(mark))
        {
            let rest = source.get(mark..).unwrap_or_default();
            at = mark.saturating_add(1);
            if rest.starts_with(COMMENT.0) {
                let inner = mark.saturating_add(COMMENT.0.len());
                if last < Some(inner) {
                    break;
                }
                if let Some(close) = next(source, inner, COMMENT.1) {
                    text.push_str(source.get(kept..mark).unwrap_or_default());
                    kept = close.saturating_add(COMMENT.1.len());
                    comments.push(mark..kept);
                    taken = taken.saturating_add(kept.saturating_sub(mark));
                    let cut = text.len();
                    cuts.push(Cut { at: cut, taken });
                    at = kept;
                }
            } else if let Some((_, close, last)) =
                ends.iter().find(|(name, ..)| opens(source, mark, name))
                && *last >= Some(at)
            {
                at = next(source, at, close).unwrap_or(at);
            }
        }
        let text = if cuts.is_empty() {
            Cow::Borrowed(source)
        } else {
            text.push_str(source.get(kept..).unwrap_or_default());
            Cow::Owned(text)
        };
        Self {
            source,
            text,
            lines: Lines::new(source),
            cuts,
            comments,
        }
    }

    /// Keeps each comment that was taken out in `facts`.
    pub(super) fn comments(&self, facts: &mut Facts) {
        for comment in &self.comments {
            let whole = self.source.get(comment.clone()).unwrap_or_default();
            let at = self.lines.locate(comment.clone());
            facts.comment(CommentKind::Markup, whole, COMMENT, at);
        }
    }

    /// The text without comments, which every place below is in.
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    /// The template as it is written, its comments in it.
    pub(super) fn original(&self) -> &'source str {
        self.source
    }

    /// Where `part` of the text is in the template. A comment at either end
    /// of it is outside of it.
    pub(super) fn locate(&self, part: Range<usize>) -> Location {
        let start = self.before(part.start, |cut| cut.at <= part.start);
        let end = self.before(part.end, |cut| cut.at < part.end);
        self.lines.locate(start..end)
    }

    /// Where the byte at `at` of the text is in the template, after the
    /// comments that `before` answers yes for.
    fn before(&self, at: usize, before: impl Fn(&Cut) -> bool) -> usize {
        let cuts = self.cuts.partition_point(before);
        let last = cuts.checked_sub(1).and_then(|last| self.cuts.get(last));
        at.saturating_add(last.map_or(0, |cut| cut.taken))
    }

    /// The pieces of `part` between the comments that were in it.
    pub(super) fn pieces(&self, part: Range<usize>) -> impl Iterator<Item = Range<usize>> {
        let first = self.cuts.partition_point(|cut| cut.at <= part.start);
        let inside = self.cuts.get(first..).unwrap_or_default().iter();
        let mut from = part.start;
        inside
            .map(|cut| cut.at)
            .take_while(move |at| *at < part.end)
            .chain([part.end])
            .map(move |to| std::mem::replace(&mut from, to)..to)
    }
}

/// Whether the `@` at `at` opens the block of `name`: it starts a directive
/// of that name, in any case, without arguments.
fn opens(source: &str, at: usize, name: &str) -> bool {
    let word = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'_';
    let bytes = source.as_bytes();
    let start = at.saturating_add(1);
    let end = start.saturating_add(name.len());
    let named = source
        .get(start..end)
        .is_some_and(|written| written.eq_ignore_ascii_case(name));
    let before = bytes.get(at.wrapping_sub(1));
    if !named || before.is_some_and(|byte| word(byte) || *byte == b'@') {
        return false;
    }
    let after = source.get(end..).unwrap_or_default();
    // `@php(…)` is a directive with arguments, and no block.
    let given = name == "php" && after.trim_start_matches([' ', '\t']).starts_with('(');
    !given && !after.as_bytes().first().is_some_and(word)
}
