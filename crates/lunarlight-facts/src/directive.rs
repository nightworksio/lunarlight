//! A tool's directives in the comments of a source, what each covers, and
//! the fact each is on.

use std::cmp::Reverse;
use std::collections::BTreeMap;

use lunarlight_directive::{Comment as Handed, Covers, Directive, resolve};

use lunarlight_lines::{Ends, Lines};

use crate::{Facts, Location};

/// A directive one of the comments holds, what it covers, and the fact it
/// is on.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Directed {
    /// The index of its comment, in [`Facts::comments`].
    pub comment: usize,
    /// The directive.
    pub directive: Directive,
    /// What it covers, in lines. One that covers nothing says why.
    pub covers: Covers,
    /// The fact it is on: the outermost of those that start on the first
    /// line it covers, the first of them where two start at one byte and
    /// end at one. None for a file, an enable, what covers nothing, and a
    /// line no fact starts on.
    pub on: Option<Fact>,
}

/// A fact, by its list and its index there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum Fact {
    /// One of [`Facts::declarations`].
    Declaration(usize),
    /// One of [`Facts::calls`].
    Call(usize),
    /// One of [`Facts::attributes`].
    Attribute(usize),
    /// One of [`Facts::strings`].
    Literal(usize),
    /// One of [`Facts::exits`].
    Exit(usize),
    /// One of [`Facts::bindings`].
    Binding(usize),
    /// One of [`Facts::imports`].
    Import(usize),
}

/// The fact a line holds, by where it starts, then by how far it reaches,
/// the furthest first, and then by its list, in the order [`Fact`] names
/// them.
type Outermost = (usize, Reverse<usize>, Fact);

impl Facts {
    /// The directives for `tool` that the comments of `source` hold, the
    /// source these facts were read from: what each covers, as
    /// `lunarlight_directive::resolve` answers it, and the fact it is on.
    /// Every directive is answered, one that covers nothing too.
    ///
    /// A comment trails code where something but blanks is before it on
    /// its line, and a directive in it then covers that line. Between its
    /// elements JSX has no comment but one in braces, `{/* … */}`, so a
    /// comment whose braces are all its line holds besides blanks is
    /// alone on it, and covers the next.
    ///
    /// ```
    /// use lunarlight_facts::{Covers, Fact, php};
    ///
    /// let source = "<?php\n// lint-ignore-next-line\nf();\ng(); // lint-ignore\n";
    /// let facts = php::read(source);
    /// let directed = facts.directives(source, "lint");
    /// assert_eq!(directed[0].covers, Covers::Lines { first: 3, last: 3, rules: vec![] });
    /// assert_eq!(directed[0].on, Some(Fact::Call(0)));
    /// assert_eq!(directed[1].on, Some(Fact::Call(1)));
    /// ```
    #[must_use]
    pub fn directives(&self, source: &str, tool: &str) -> Vec<Directed> {
        let lines = Lines::with_ends(source, Ends::Newline);
        let handed = self.comments.iter().map(|comment| {
            let at = comment.at;
            let first = at.position.line;
            let last = lines.line_of(at.end.saturating_sub(1).max(at.start));
            let before = lines
                .line(first)
                .and_then(|line| source.get(line.whole.start..at.start.max(line.whole.start)))
                .unwrap_or_default();
            let after = lines
                .line(last)
                .and_then(|line| source.get(at.end.min(line.whole.end)..line.whole.end))
                .unwrap_or_default();
            Handed {
                text: &comment.text,
                first,
                last,
                trailing: !before.trim().is_empty() && !braced(before, after),
            }
        });
        let reaches = resolve(tool, handed, lines.count());
        let starts = self.starts();
        reaches
            .into_iter()
            .map(|reach| {
                let first = match reach.covers {
                    Covers::Lines { first, .. } | Covers::Unclosed { first, .. } => Some(first),
                    _ => None,
                };
                Directed {
                    comment: reach.comment,
                    on: first
                        .and_then(|line| starts.get(&line))
                        .map(|(.., fact)| *fact),
                    directive: reach.directive,
                    covers: reach.covers,
                }
            })
            .collect()
    }

    /// The outermost fact that starts on each line, by its line.
    fn starts(&self) -> BTreeMap<usize, Outermost> {
        let mut starts: BTreeMap<usize, Outermost> = BTreeMap::new();
        let mut keep = |at: Location, fact: Fact| {
            let held = (at.start, Reverse(at.end), fact);
            starts
                .entry(at.position.line)
                .and_modify(|kept| *kept = (*kept).min(held))
                .or_insert(held);
        };
        for (index, fact) in self.declarations.iter().enumerate() {
            keep(fact.at, Fact::Declaration(index));
        }
        for (index, fact) in self.calls.iter().enumerate() {
            keep(fact.at, Fact::Call(index));
        }
        for (index, fact) in self.attributes.iter().enumerate() {
            keep(fact.at, Fact::Attribute(index));
        }
        for (index, fact) in self.strings.iter().enumerate() {
            keep(fact.at, Fact::Literal(index));
        }
        for (index, fact) in self.exits.iter().enumerate() {
            keep(fact.at, Fact::Exit(index));
        }
        for (index, fact) in self.bindings.iter().enumerate() {
            keep(fact.at, Fact::Binding(index));
        }
        for (index, fact) in self.imports.iter().enumerate() {
            keep(fact.at, Fact::Import(index));
        }
        starts
    }
}

/// Whether a comment with `before` it on its first line and `after` it on
/// its last is all that a pair of braces holds, and they are all the line
/// holds besides blanks: JSX's `{/* … */}`.
fn braced(before: &str, after: &str) -> bool {
    before.trim() == "{" && after.trim() == "}"
}

#[cfg(test)]
mod tests;
