//! What each directive of a file covers, its comments read in their order.

use std::collections::{BTreeMap, BTreeSet};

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
///
/// A directive that names rules covers each of them on lines of its own,
/// and one that names none covers every rule. So that a tool need not keep
/// the books of each rule again, a span tells the last line of each rule
/// it names, and of each rule an enable takes out of a region of every
/// rule.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Covers {
    /// The lines from `first` to `last`, both of them.
    Lines {
        /// The first line it covers, counted from 1.
        first: usize,
        /// The last line it covers: the last that any rule of it is
        /// covered on.
        last: usize,
        /// Each rule whose own span is told, once, with the last line it is
        /// covered on, from `first`. Of a directive that names rules, these
        /// are the rules it names, in the order it names them first. Of a
        /// region of every rule, they are the rules an enable takes out of
        /// it before its end, in the order they are taken out, and every
        /// rule not told is covered to `last`.
        rules: Vec<(String, usize)>,
    },
    /// The lines from `first` to the end of the file: a region that no
    /// enable ends.
    Unclosed {
        /// The first line it covers, counted from 1.
        first: usize,
        /// Each rule whose own span is told, as for [`Covers::Lines`],
        /// with the line of the enable that ends it, or none for a rule
        /// no enable ends, which is covered to the end of the file.
        rules: Vec<(String, Option<usize>)>,
    },
    /// The whole file.
    File,
    /// What an enable ends of the regions that name rules: each rule it
    /// enables again, by the index of its region among the reaches and the
    /// rule's name, in the order of the regions. A region ends with the
    /// last of its rules, and [`Covers::Lines`] of its reach says where.
    /// An enable of no rule ends every open region and names each rule of
    /// a region that names rules not enabled again yet, and a region of
    /// every rule with none.
    Ends(Vec<(usize, Option<String>)>),
    /// The regions of every rule that an enable of named rules takes those
    /// rules out of, by their index among the reaches, where no region
    /// that names one of them waits for it. Each such region tells the
    /// rules taken out, in [`Covers::Lines`] or [`Covers::Unclosed`].
    Narrows(Vec<usize>),
    /// Nothing, for the reason it says.
    Nothing(Nothing),
}

/// Why a directive covers nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Nothing {
    /// The line after it is none: it ends on the last line of the file.
    PastTheEnd,
    /// An enable that no open region of its rules waits for, and that
    /// takes none of them out of an open region of every rule.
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
/// A rule of a region of `<tool>-disable` ends on the line of the enable
/// that enables it again, and the region with the last of its rules. A
/// region that names no rule ends on the line of an enable that names
/// none, and an enable that names rules takes them out of it there, the
/// "every rule but these" of many linters. An enable that names no rule
/// ends every region that is open.
///
/// An enable that names rules answers the rules it ends of regions that
/// name them, [`Covers::Ends`]; where it ends none, the regions of every
/// rule it takes them out of, [`Covers::Narrows`]; and where it does
/// neither, [`Nothing::Unmatched`]. A region of every rule tells the rules
/// taken out of it whichever the enable answers.
///
/// ```
/// use lunarlight_directive::{Comment, Covers, resolve};
///
/// let comments = [
///     Comment { text: " lint-disable a b", first: 2, last: 2, trailing: false },
///     Comment { text: " lint-enable a", first: 4, last: 4, trailing: false },
///     Comment { text: " lint-enable b", first: 5, last: 5, trailing: false },
///     Comment { text: " lint-ignore", first: 7, last: 7, trailing: true },
/// ];
/// let reaches = resolve("lint", comments, 9);
/// let rules = vec![("a".to_owned(), 4), ("b".to_owned(), 5)];
/// assert_eq!(reaches[0].covers, Covers::Lines { first: 2, last: 5, rules });
/// assert_eq!(reaches[1].covers, Covers::Ends(vec![(0, Some("a".to_owned()))]));
/// assert_eq!(reaches[2].covers, Covers::Ends(vec![(0, Some("b".to_owned()))]));
/// assert_eq!(reaches[3].covers, Covers::Lines { first: 7, last: 7, rules: vec![] });
/// ```
#[must_use]
pub fn resolve<'text>(
    tool: &str,
    comments: impl IntoIterator<Item = Comment<'text>>,
    lines: usize,
) -> Vec<Reach> {
    let mut reaches = Vec::new();
    let mut open = Open::default();
    for (index, comment) in comments.into_iter().enumerate() {
        let Some(directive) = read(comment.text, tool) else {
            continue;
        };
        let next = comment.last.saturating_add(1);
        let covers = match directive.form {
            Form::IgnoreFile => Some(Covers::File),
            Form::Ignore if comment.trailing => Some(line(comment.first, &directive.rules)),
            Form::Ignore | Form::IgnoreNextLine if next <= lines => {
                Some(line(next, &directive.rules))
            }
            Form::Ignore | Form::IgnoreNextLine => Some(Covers::Nothing(Nothing::PastTheEnd)),
            // What a region covers is known once every comment was read.
            Form::Disable => {
                open.disable(reaches.len(), comment.first, &directive.rules);
                None
            }
            Form::Enable => Some(open.enable(&directive.rules, comment.first)),
        };
        reaches.push((index, directive, covers));
    }
    let told = reaches.into_iter().enumerate();
    told.map(|(at, (comment, directive, covers))| Reach {
        comment,
        directive,
        covers: covers.unwrap_or_else(|| open.covers(at)),
    })
    .collect()
}

/// The one line `at`, for each of `rules`.
fn line(at: usize, rules: &[String]) -> Covers {
    Covers::Lines {
        first: at,
        last: at,
        rules: distinct(rules)
            .into_iter()
            .map(|rule| (rule.clone(), at))
            .collect(),
    }
}

/// Each of `rules` once, in the order they are named first.
fn distinct(rules: &[String]) -> Vec<&String> {
    let mut seen = BTreeSet::new();
    let mut distinct = Vec::new();
    for rule in rules {
        if seen.insert(rule) {
            distinct.push(rule);
        }
    }
    distinct
}

/// A region, as its reach tells it.
#[derive(Default)]
struct Region {
    /// The line of its disable.
    first: usize,
    /// The line it ends on, once an enable ended it.
    last: Option<usize>,
    /// The rules it names, and those taken out of one that names none, each
    /// with the line it is enabled again on.
    rules: Vec<(String, Option<usize>)>,
}

/// The regions, each by the index of its reach, and which are open. Each rule a
/// region names is enabled once, so the work is the number of rules the
/// directives name, however they are laid out, and the regions of every
/// rule that an enable narrows, each of which it names.
#[derive(Default)]
struct Open {
    regions: BTreeMap<usize, Region>,
    /// For each rule, the open regions that name it and wait for it, each
    /// with the rule's place among those its reach tells.
    waiting: BTreeMap<String, Vec<(usize, usize)>>,
    /// For each open region that names rules, how many of them are not
    /// enabled again yet.
    left: BTreeMap<usize, usize>,
    /// For each open region that names no rule, the rules taken out of it.
    every: BTreeMap<usize, BTreeSet<String>>,
}

impl Open {
    /// Opens the region of `reach` on the line `first`, of `rules`, each it
    /// names once, none enabled again yet. A rule it names twice waits once.
    fn disable(&mut self, reach: usize, first: usize, rules: &[String]) {
        let mut region = Region {
            first,
            ..Region::default()
        };
        let named = distinct(rules);
        if named.is_empty() {
            self.every.insert(reach, BTreeSet::new());
        } else {
            self.left.insert(reach, named.len());
        }
        for (at, rule) in named.into_iter().enumerate() {
            let waiting = self.waiting.entry(rule.clone()).or_default();
            waiting.push((reach, at));
            region.rules.push((rule.clone(), None));
        }
        self.regions.insert(reach, region);
    }

    /// What the region of `reach` covers, once every comment was read. A rule
    /// of it that no enable names ends where it does.
    fn covers(&mut self, reach: usize) -> Covers {
        let Region { first, last, rules } = self.regions.remove(&reach).unwrap_or_default();
        match last {
            Some(last) => {
                let rules = rules.into_iter();
                let rules = rules.map(|(rule, enabled)| (rule, enabled.unwrap_or(last)));
                Covers::Lines {
                    first,
                    last,
                    rules: rules.collect(),
                }
            }
            None => Covers::Unclosed { first, rules },
        }
    }

    /// Ends the region of `reach` on `line`, and answers the rules of it that
    /// no enable has enabled again, in its order, which end there too.
    fn close(&mut self, reach: usize, line: usize) -> Vec<String> {
        let region = self.regions.entry(reach).or_default();
        region.last = Some(line);
        let left = region.rules.iter().filter(|(_, enabled)| enabled.is_none());
        left.map(|(rule, _)| rule.clone()).collect()
    }

    /// Enables `rules` again on `line`, every rule where it names none,
    /// notes where each ends in their regions, and answers what the enable
    /// covers.
    fn enable(&mut self, rules: &[String], line: usize) -> Covers {
        if rules.is_empty() {
            return self.enable_every(line);
        }
        let mut ends = Vec::new();
        let mut narrows = BTreeSet::new();
        for rule in rules {
            for (region, at) in self.waiting.remove(rule).unwrap_or_default() {
                // A region waits for a rule only while it is open, and an
                // open region is known and has a count.
                let told = self.regions.entry(region).or_default();
                let named = told.rules.iter_mut().skip(at).take(1);
                named.for_each(|(_, enabled)| *enabled = Some(line));
                ends.push((region, Some(rule.clone())));
                let left = self.left.entry(region).or_default();
                *left = left.saturating_sub(1);
                if *left == 0 {
                    self.left.remove(&region);
                    self.close(region, line);
                }
            }
            for (region, out) in &mut self.every {
                if out.insert(rule.clone()) {
                    narrows.insert(*region);
                    let told = self.regions.entry(*region).or_default();
                    told.rules.push((rule.clone(), Some(line)));
                }
            }
        }
        // The regions of one rule wait in their order, and a sort that
        // keeps the order of equals keeps the rules of one region in the
        // order the enable names them.
        ends.sort_by_key(|(region, _)| *region);
        match (ends.is_empty(), narrows.is_empty()) {
            (false, _) => Covers::Ends(ends),
            (true, true) => Covers::Nothing(Nothing::Unmatched),
            (true, false) => Covers::Narrows(narrows.into_iter().collect()),
        }
    }

    /// Ends every open region on `line`, and answers the rules that ends
    /// of each, in the order of the regions. A region that names rules has
    /// one not enabled again while it is open, so a region that answers
    /// none is one of every rule.
    fn enable_every(&mut self, line: usize) -> Covers {
        self.waiting.clear();
        let mut regions: Vec<usize> = std::mem::take(&mut self.left)
            .into_keys()
            .chain(std::mem::take(&mut self.every).into_keys())
            .collect();
        regions.sort_unstable();
        let mut ends = Vec::new();
        for region in regions {
            let ended = self.close(region, line);
            if ended.is_empty() {
                ends.push((region, None));
            }
            ends.extend(ended.into_iter().map(|rule| (region, Some(rule))));
        }
        if ends.is_empty() {
            Covers::Nothing(Nothing::Unmatched)
        } else {
            Covers::Ends(ends)
        }
    }
}

#[cfg(test)]
mod tests;
