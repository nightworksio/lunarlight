//! What each directive of a file covers, its comments read in their order.

use std::collections::BTreeMap;

use crate::read::{Directive, Form, read};

/// A comment of a file, as [`resolve`] is handed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Comment<'text> {
    /// Its text, between its marks.
    pub text: &'text str,
    /// The line it starts on, counted from 1.
    pub first: usize,
    /// The line it ends on.
    pub last: usize,
    /// Whether code is before it on the line it starts on, so that it
    /// trails that code.
    pub trailing: bool,
}

/// What a directive covers.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Covers {
    /// The lines from `first` to `last`, both of them.
    Lines {
        /// The first line it covers, counted from 1.
        first: usize,
        /// The last line it covers.
        last: usize,
    },
    /// The lines from `first` to the end of the file: a region that no
    /// enable ends.
    Unclosed {
        /// The first line it covers, counted from 1.
        first: usize,
    },
    /// The whole file.
    File,
    /// The regions an enable ends, each by its index among the reaches. An
    /// enable that enables again some of the rules of a region and not all
    /// of them ends none, and the list is empty.
    Ends(Vec<usize>),
    /// Nothing, for the reason it says.
    Nothing(Nothing),
}

/// Why a directive covers nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Nothing {
    /// The line after it is none: it ends on the last line of the file.
    PastTheEnd,
    /// An enable that no open region of its rules waits for.
    Unmatched,
}

/// A directive and what it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Reach {
    /// The index of its comment among those handed over.
    pub comment: usize,
    /// The directive.
    pub directive: Directive,
    /// What it covers.
    pub covers: Covers,
}

/// What each directive for `tool` covers, of a file of `lines` lines whose
/// comments are handed over in their order. A comment that holds no
/// directive gives nothing; every one that holds one gives a reach, those
/// that cover nothing too, so a tool can say that one is of no use.
///
/// A region of `<tool>-disable` ends on the line of the enable that
/// enables the last of its rules again, and one that names no rule on the
/// line of an enable that names none. An enable that names no rule ends
/// every region that is open.
///
/// ```
/// use lunarlight_directive::{Comment, Covers, resolve};
///
/// let comments = [
///     Comment { text: " lint-disable a", first: 2, last: 2, trailing: false },
///     Comment { text: " lint-enable a", first: 5, last: 5, trailing: false },
///     Comment { text: " lint-ignore", first: 7, last: 7, trailing: true },
/// ];
/// let reaches = resolve("lint", comments, 9);
/// assert_eq!(reaches[0].covers, Covers::Lines { first: 2, last: 5 });
/// assert_eq!(reaches[1].covers, Covers::Ends(vec![0]));
/// assert_eq!(reaches[2].covers, Covers::Lines { first: 7, last: 7 });
/// ```
#[must_use]
pub fn resolve<'text>(
    tool: &str,
    comments: impl IntoIterator<Item = Comment<'text>>,
    lines: usize,
) -> Vec<Reach> {
    let mut reaches: Vec<Reach> = Vec::new();
    let mut open = Open::default();
    for (index, comment) in comments.into_iter().enumerate() {
        let Some(directive) = read(comment.text, tool) else {
            continue;
        };
        let next = comment.last.saturating_add(1);
        let covers = match directive.form {
            Form::IgnoreFile => Covers::File,
            Form::Ignore if comment.trailing => Covers::Lines {
                first: comment.first,
                last: comment.first,
            },
            Form::Ignore | Form::IgnoreNextLine if next <= lines => Covers::Lines {
                first: next,
                last: next,
            },
            Form::Ignore | Form::IgnoreNextLine => Covers::Nothing(Nothing::PastTheEnd),
            Form::Disable => {
                open.disable(reaches.len(), &directive.rules);
                Covers::Unclosed {
                    first: comment.first,
                }
            }
            Form::Enable => match open.enable(&directive.rules) {
                None => Covers::Nothing(Nothing::Unmatched),
                Some(ended) => {
                    for region in &ended {
                        if let Some(reach) = reaches.get_mut(*region)
                            && let Covers::Unclosed { first } = reach.covers
                        {
                            reach.covers = Covers::Lines {
                                first,
                                last: comment.first,
                            };
                        }
                    }
                    Covers::Ends(ended)
                }
            },
        };
        reaches.push(Reach {
            comment: index,
            directive,
            covers,
        });
    }
    reaches
}

/// The regions that are open, each by the index of its reach. Each rule
/// a region names is enabled once, so the work is the number of rules the
/// directives name, however they are laid out.
#[derive(Default)]
struct Open {
    /// For each rule, the open regions that wait for it.
    waiting: BTreeMap<String, Vec<usize>>,
    /// For each open region, how many of the rules it names are not enabled
    /// again yet: none for a region that names no rule, which no rule
    /// waits for, so an enable of no rule alone ends it.
    left: BTreeMap<usize, usize>,
}

impl Open {
    /// Opens the region of `reach`, of `rules`. A rule it names twice
    /// waits twice and is counted twice, so one enable of it counts both.
    fn disable(&mut self, reach: usize, rules: &[String]) {
        self.left.insert(reach, rules.len());
        for rule in rules {
            self.waiting.entry(rule.clone()).or_default().push(reach);
        }
    }

    /// Enables `rules` again, every rule where it names none, and answers
    /// the regions that ends, in order: nothing where no open region waits
    /// for any of them.
    fn enable(&mut self, rules: &[String]) -> Option<Vec<usize>> {
        if rules.is_empty() {
            self.waiting.clear();
            let ended: Vec<usize> = std::mem::take(&mut self.left).into_keys().collect();
            return (!ended.is_empty()).then_some(ended);
        }
        let mut ended = Vec::new();
        let mut waited = false;
        for rule in rules {
            for region in self.waiting.remove(rule).unwrap_or_default() {
                waited = true;
                // A region waits for a rule only while it is open, and an
                // open region has a count.
                let left = self.left.entry(region).or_default();
                *left = left.saturating_sub(1);
                if *left == 0 {
                    self.left.remove(&region);
                    ended.push(region);
                }
            }
        }
        ended.sort_unstable();
        waited.then_some(ended)
    }
}

#[cfg(test)]
mod tests;
