//! The names a text holds, and what is left of those it lost.

use std::collections::BTreeMap;
use std::ops::Range;

use crate::marker::{self, CHECKED, CLOSE, END, LEAD, START};

/// What ends the tags of a flag, such as Scotland's, as ASCII. No marker
/// holds it.
const CANCEL: char = '\u{7F}';

/// A name a text holds, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    name: String,
    range: Range<usize>,
    plain: Range<usize>,
    whole: bool,
}

impl Mark {
    /// The name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The bytes of the text that was read between its two markers, with
    /// every other marker among them. To the text's end where its end is
    /// missing.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }

    /// The same, as bytes of [`Reading::plain`].
    #[must_use]
    pub fn plain(&self) -> Range<usize> {
        self.plain.clone()
    }

    /// Whether the marker after it is there. Where it is not, the text was
    /// cut, or goes on where it was not read.
    #[must_use]
    pub const fn is_whole(&self) -> bool {
        self.whole
    }
}

/// What is wrong with a marker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum FaultKind {
    /// A part of it is missing: it was cut.
    Cut,
    /// It begins and ends as a marker does, and what it holds is not what
    /// its check says, or names more than [`MOST_NAME`](crate::MOST_NAME)
    /// bytes, which no marker written here does.
    Changed,
    /// It is the marker after a text, and the one before it is not there.
    Unstarted,
}

impl FaultKind {
    /// Every kind, in the order of the variants.
    pub const ALL: [Self; 3] = [Self::Cut, Self::Changed, Self::Unstarted];

    /// Its name, in `snake_case`, the same in every language.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cut => "cut",
            Self::Changed => "changed",
            Self::Unstarted => "unstarted",
        }
    }
}

/// A marker that names nothing, and where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fault {
    kind: FaultKind,
    range: Range<usize>,
}

impl Fault {
    /// What is wrong with it.
    #[must_use]
    pub const fn kind(&self) -> FaultKind {
        self.kind
    }

    /// Its bytes in the text that was read.
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.range.clone()
    }
}

/// What a text holds: its marks, the markers that name nothing, and the
/// text without any of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reading {
    plain: String,
    marks: Vec<Mark>,
    faults: Vec<Fault>,
}

impl Reading {
    /// The text without its markers, whole or not.
    #[must_use]
    pub fn plain(&self) -> &str {
        &self.plain
    }

    /// The names, in the order their texts begin.
    #[must_use]
    pub fn marks(&self) -> &[Mark] {
        &self.marks
    }

    /// The markers that name nothing, in the order of the text.
    #[must_use]
    pub fn faults(&self) -> &[Fault] {
        &self.faults
    }
}

/// The names `text` holds, and where each is.
///
/// An end closes the start nearest before it that has the same check and is
/// not closed, whatever else begins or ends between them: an end carries
/// its name's check alone, which two names share once in about sixteen
/// million. The tags of a flag are no marker, and any other tag character
/// that is in no marker is a part of one that was cut.
#[must_use]
pub fn read(text: &str) -> Reading {
    let mut reader = Reader {
        text,
        plain: String::new(),
        at: 0,
        marks: Vec::new(),
        faults: Vec::new(),
        open: BTreeMap::new(),
    };
    let mut from = 0;
    while let Some(tags) = tags(text, from) {
        from = tags.end;
        reader.run(&tags);
    }
    reader.keep(text.len());
    let (range, plain) = (text.len(), reader.plain.len());
    for mark in reader.marks.iter_mut().filter(|mark| !mark.whole) {
        mark.range.end = range;
        mark.plain.end = plain;
    }
    Reading {
        plain: reader.plain,
        marks: reader.marks,
        faults: reader.faults,
    }
}

/// Tag characters that follow each other.
struct Tags {
    /// Each as its ASCII, and where it begins.
    signs: Vec<(usize, char)>,
    /// Where the last of them ends.
    end: usize,
}

/// The tag characters nearest after `from`.
fn tags(text: &str, from: usize) -> Option<Tags> {
    let rest = text.get(from..)?;
    let mut signs = Vec::new();
    let mut end = 0;
    for (at, character) in rest.char_indices() {
        let at = at.saturating_add(from);
        if let Some(sign) = marker::ascii(character) {
            signs.push((at, sign));
            end = at.saturating_add(character.len_utf8());
        } else if !signs.is_empty() {
            break;
        }
    }
    (!signs.is_empty()).then_some(Tags { signs, end })
}

struct Reader<'a> {
    text: &'a str,
    plain: String,
    /// Where the text is read: all before it is in `plain`, or is a marker.
    at: usize,
    marks: Vec<Mark>,
    faults: Vec<Fault>,
    /// The marks that are not closed, by their check, the nearest last.
    open: BTreeMap<String, Vec<usize>>,
}

impl Reader<'_> {
    /// The text up to `to`, which is no marker.
    fn keep(&mut self, to: usize) {
        self.plain
            .push_str(self.text.get(self.at..to).unwrap_or_default());
        self.at = to;
    }

    /// The markers in `tags`, one after the other.
    fn run(&mut self, tags: &Tags) {
        let mut rest = tags.signs.as_slice();
        while let Some((&(start, first), after)) = rest.split_first() {
            // What begins here goes on to a character that ends a marker or
            // a flag, or to where the next marker begins.
            let ends = |(_, sign): &(usize, char)| matches!(*sign, START | END | CLOSE | CANCEL);
            let alone = matches!(first, CLOSE | CANCEL);
            let long = after.iter().position(ends).filter(|_| !alone);
            let long = long.unwrap_or(if alone { 0 } else { after.len() });
            let (held, left) = after.split_at_checked(long).unwrap_or_default();
            let last = left.first().map(|(_, sign)| *sign).filter(|_| !alone);
            rest = match last {
                Some(CLOSE | CANCEL) => left.get(1..).unwrap_or_default(),
                _ => left,
            };
            let begins = matches!(first, START | END);
            if first == CANCEL || (!begins && last == Some(CANCEL)) {
                continue;
            }
            let end = rest.first().map_or(tags.end, |(at, _)| *at);
            let held: String = held.iter().map(|(_, sign)| *sign).collect();
            let whole = begins && last == Some(CLOSE);
            self.marker(start, end, whole.then_some((first, held.as_str())));
        }
    }

    /// The marker at `start` to `end`: the character it begins with and
    /// what it holds, or none where it was cut.
    fn marker(&mut self, start: usize, end: usize, told: Option<(char, &str)>) {
        let before = self.text.get(self.at..start).unwrap_or_default();
        let lead = if before.ends_with(LEAD) {
            LEAD.len_utf8()
        } else {
            0
        };
        let start = start.saturating_sub(lead);
        self.keep(start);
        self.at = end;
        let read = told.map_or(Err(FaultKind::Cut), |(first, held)| {
            self.told(first == START, held, start, end)
        });
        if let Err(kind) = read {
            let range = start..end;
            self.faults.push(Fault { kind, range });
        }
    }

    /// The marker that holds `held` opened, where it `starts` a text, or the
    /// one it ends closed.
    fn told(&mut self, starts: bool, held: &str, from: usize, to: usize) -> Result<(), FaultKind> {
        let long = held.len().saturating_sub(CHECKED);
        let (name, check) = held.split_at_checked(long).unwrap_or_default();
        let plain = self.plain.len();
        if starts {
            let name = marker::name(name, check).ok_or(FaultKind::Changed)?;
            let open = self.open.entry(check.to_owned()).or_default();
            open.push(self.marks.len());
            self.marks.push(Mark {
                name,
                range: to..to,
                plain: plain..plain,
                whole: false,
            });
            return Ok(());
        }
        if !name.is_empty() || check.len() != CHECKED {
            return Err(FaultKind::Changed);
        }
        let open = self.open.get_mut(check).and_then(Vec::pop);
        let mark = open.and_then(|open| self.marks.get_mut(open));
        let mark = mark.ok_or(FaultKind::Unstarted)?;
        mark.range.end = from;
        mark.plain.end = plain;
        mark.whole = true;
        Ok(())
    }
}
