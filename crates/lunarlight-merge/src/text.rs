//! Two texts merged by their lines, over the text both started from.

use std::collections::BTreeMap;
use std::fmt;
use std::ops::Range;

use lunarlight_lines::{Ends, split};

use crate::diff::{Change, changes};
use crate::{Error, Kind, Limits, Side, Version};

/// What opens a conflict, before ours' lines.
pub const MARKER_OURS: &str = "<<<<<<<";
/// What opens the base's lines of a conflict, where they are written.
pub const MARKER_BASE: &str = "|||||||";
/// What parts ours' lines of a conflict, or the base's, from theirs'.
pub const MARKER_THEIRS: &str = "=======";
/// What closes a conflict, after theirs' lines.
pub const MARKER_END: &str = ">>>>>>>";

/// How three texts are merged: within which [`Limits`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextOptions {
    limits: Limits,
}

/// [`TextOptions::new`].
impl Default for TextOptions {
    fn default() -> Self {
        Self::new()
    }
}

impl TextOptions {
    /// Within the merge's own limits.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            limits: Limits::new(),
        }
    }

    /// The same options, merging within `limits`.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// The limits texts are merged within.
    #[must_use]
    pub const fn within(&self) -> Limits {
        self.limits
    }
}

/// A part of a merged text.
///
/// Each holds its lines as they were written, line ends and all, so the
/// parts one after another are a text again.
#[derive(Clone, PartialEq, Eq)]
pub enum Hunk {
    /// Lines that are settled: those neither side changed, those one side
    /// changed, and those both changed to the same.
    Clean(String),
    /// Lines both sides changed, each to something else, with no line both
    /// kept between the changes.
    Conflict {
        /// The lines as the base has them.
        base: String,
        /// The lines as ours has them.
        ours: String,
        /// The lines as theirs has them.
        theirs: String,
    },
}

impl Hunk {
    /// Whether it is settled.
    #[must_use]
    pub const fn is_clean(&self) -> bool {
        matches!(self, Self::Clean(_))
    }
}

/// Says how long each part is and never what it says: a text may hold
/// anything its author wrote, a credential included.
impl fmt::Debug for Hunk {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clean(text) => f.debug_struct("Clean").field("bytes", &text.len()).finish(),
            Self::Conflict { base, ours, theirs } => f
                .debug_struct("Conflict")
                .field("base", &base.len())
                .field("ours", &ours.len())
                .field("theirs", &theirs.len())
                .finish(),
        }
    }
}

/// The labels a written conflict's markers carry, so a reader knows which
/// lines are whose.
///
/// A label is one line: what follows its first line end is left out, so no
/// label can end a marker early and pass for a line of the text.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Markers {
    ours: String,
    theirs: String,
    base: Option<String>,
}

impl Markers {
    /// Markers that name ours' lines `ours` and theirs' `theirs`, and leave
    /// the base's lines out. An empty label is a marker alone.
    #[must_use]
    pub fn new(ours: &str, theirs: &str) -> Self {
        Self {
            ours: one_line(ours).to_owned(),
            theirs: one_line(theirs).to_owned(),
            base: None,
        }
    }

    /// The same markers, with the base's lines written between ours' and
    /// theirs', named `base`: what a reader needs to see which side changed
    /// what.
    #[must_use]
    pub fn base(mut self, base: &str) -> Self {
        self.base = Some(one_line(base).to_owned());
        self
    }
}

/// `label` up to its first line end.
fn one_line(label: &str) -> &str {
    label.split(['\r', '\n']).next().unwrap_or_default()
}

/// Three texts merged: the parts that are settled, and the parts the sides
/// disagree on.
#[derive(Clone, PartialEq, Eq)]
pub struct TextMerge {
    /// The parts, in the order of the text. No two settled parts follow
    /// one another, and none is empty.
    pub hunks: Vec<Hunk>,
    /// Whether every part is settled, so that the parts are the merged
    /// text.
    pub clean: bool,
}

impl TextMerge {
    /// The merged text, where every part of it is settled.
    #[must_use]
    pub fn text(&self) -> Option<String> {
        let settled = self.hunks.iter().map(|hunk| match hunk {
            Hunk::Clean(text) => Some(text.as_str()),
            Hunk::Conflict { .. } => None,
        });
        settled.collect()
    }

    /// The merged text with each conflict written between markers, as
    /// `git` writes one:
    ///
    /// ```text
    /// <<<<<<< ours
    /// the lines as ours has them
    /// ||||||| base
    /// the lines as the base has them
    /// =======
    /// the lines as theirs has them
    /// >>>>>>> theirs
    /// ```
    ///
    /// The base's lines and their marker are written only where `markers`
    /// names them. A marker ends as the first line of the merge that has a
    /// line end does, with `\r\n` or `\n`, and with `\n` where no line has
    /// one. Lines that do not end in a line end, the last of a text, are
    /// given the marker's before the next marker, which is the one place a
    /// byte is written that no text had.
    #[must_use]
    pub fn written(&self, markers: &Markers) -> String {
        let end = self.line_end();
        let mut out = String::new();
        for hunk in &self.hunks {
            match hunk {
                Hunk::Clean(text) => out.push_str(text),
                Hunk::Conflict { base, ours, theirs } => {
                    marker(&mut out, MARKER_OURS, &markers.ours, end);
                    out.push_str(ours);
                    if let Some(label) = &markers.base {
                        marker(&mut out, MARKER_BASE, label, end);
                        out.push_str(base);
                    }
                    marker(&mut out, MARKER_THEIRS, "", end);
                    out.push_str(theirs);
                    marker(&mut out, MARKER_END, &markers.theirs, end);
                }
            }
        }
        out
    }

    /// The line end of the first line that has one, reading each conflict
    /// in the order it is written, or `\n` where no line has one.
    fn line_end(&self) -> &'static str {
        let mut texts = self.hunks.iter().flat_map(|hunk| match hunk {
            Hunk::Clean(text) => [text.as_str(), "", ""],
            Hunk::Conflict { base, ours, theirs } => [ours, base, theirs].map(String::as_str),
        });
        let crlf = texts.find_map(|text| {
            let at = text.find('\n')?;
            let before = at
                .checked_sub(1)
                .and_then(|before| text.as_bytes().get(before));
            Some(before == Some(&b'\r'))
        });
        if crlf == Some(true) { "\r\n" } else { "\n" }
    }
}

/// `sign`, and `label` after a space where there is one, on a line of
/// their own in `out`, ended with `end`.
fn marker(out: &mut String, sign: &str, label: &str, end: &str) {
    if !out.is_empty() && !out.ends_with('\n') {
        out.push_str(end);
    }
    out.push_str(sign);
    if !label.is_empty() {
        out.push(' ');
        out.push_str(label);
    }
    out.push_str(end);
}

/// Says how many parts there are and never what they say: a text may hold
/// anything its author wrote, a credential included.
impl fmt::Debug for TextMerge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TextMerge")
            .field("hunks", &self.hunks)
            .field("clean", &self.clean)
            .finish()
    }
}

/// `ours` and `theirs` merged over `base`, the text both started from,
/// line by line.
///
/// A line is its bytes up to and with its line end, `\n` or `\r\n`, as
/// `git` counts lines, so a line whose line end a side changed is a line
/// that side changed, and the last line of a text is another line with a
/// line end than without. Every line of the merge is a line of one of the
/// three texts, as it was written.
///
/// Each side's changes are the runs of lines by which it differs from the
/// base, in the shortest list of lines left out and put in. Lines neither
/// side changed are kept. A run one side changed is taken as that side has
/// it. Runs of the two sides that share a line of the base, or that touch
/// with no line both kept between them, are one run, which is settled where
/// both sides have the same lines for it and is a [`Hunk::Conflict`]
/// otherwise: with nothing between two changes, there is no telling in
/// which order they belong.
///
/// So a merge with theirs as the base is ours, a merge with ours as the
/// base is theirs, and a merge of two sides that are the same is that
/// text.
///
/// # Errors
///
/// A [`Kind::TooManyLines`] where a text has more lines than
/// `options`' limits take, and a [`Kind::TooManyEdits`] where a side
/// differs from the base by more lines than they take. Nothing coarser is
/// tried in place of what is refused.
///
/// ```
/// use lunarlight_merge::{Markers, TextOptions, merge_text};
///
/// let base = "one\ntwo\nthree\n";
/// let ours = "ONE\ntwo\nthree\n";
/// let theirs = "one\ntwo\nthree\nfour\n";
/// let merged = merge_text(base, ours, theirs, &TextOptions::new())?;
/// assert_eq!(merged.text().as_deref(), Some("ONE\ntwo\nthree\nfour\n"));
///
/// let theirs = "uno\ntwo\nthree\n";
/// let merged = merge_text(base, ours, theirs, &TextOptions::new())?;
/// assert!(!merged.clean);
/// assert_eq!(
///     merged.written(&Markers::new("mine", "yours")),
///     "<<<<<<< mine\nONE\n=======\nuno\n>>>>>>> yours\ntwo\nthree\n"
/// );
/// # Ok::<(), lunarlight_merge::Error>(())
/// ```
pub fn merge_text(
    base: &str,
    ours: &str,
    theirs: &str,
    options: &TextOptions,
) -> Result<TextMerge, Error> {
    let limits = options.within();
    let mut seen = BTreeMap::new();
    let mut read = |text, version| {
        let most = limits.most_lines();
        Read::of(text, &mut seen, most).ok_or(Error::new(Kind::TooManyLines { most }, version))
    };
    let base = read(base, Version::Base)?;
    let ours = read(ours, Version::Ours)?;
    let theirs = read(theirs, Version::Theirs)?;
    let differing = |side: &Read<'_>, version| {
        let most = limits.most_edits();
        changes(&base.numbers, &side.numbers, most)
            .ok_or(Error::new(Kind::TooManyEdits { most }, version))
    };
    let ours_changes = differing(&ours, Version::Ours)?;
    let theirs_changes = differing(&theirs, Version::Theirs)?;
    let mut woven = Woven::default();
    woven.weave(&base, &ours, &theirs, &ours_changes, &theirs_changes);
    let clean = woven.hunks.iter().all(Hunk::is_clean);
    Ok(TextMerge {
        hunks: woven.hunks,
        clean,
    })
}

/// A text as its lines: where each ends, and the number each is known by,
/// the same number for the same line in any of the three texts.
struct Read<'t> {
    text: &'t str,
    /// Where each line ends in the text, its line end counted.
    ends: Vec<usize>,
    /// The number of each line.
    numbers: Vec<usize>,
}

impl<'t> Read<'t> {
    /// `text` as its lines, each numbered as `seen` numbers it, or `None`
    /// where it has more than `most`.
    ///
    /// A text that ends in a line end has no line after it: the empty line
    /// an editor shows there holds nothing to merge.
    fn of(text: &'t str, seen: &mut BTreeMap<&'t str, usize>, most: usize) -> Option<Self> {
        let (mut ends, mut numbers) = (Vec::new(), Vec::new());
        for line in split(text, Ends::Newline) {
            let end = line.whole.end;
            let whole = text.get(line.whole).unwrap_or_default();
            if whole.is_empty() {
                continue;
            }
            if numbers.len() == most {
                return None;
            }
            let next = seen.len();
            numbers.push(*seen.entry(whole).or_insert(next));
            ends.push(end);
        }
        Some(Self {
            text,
            ends,
            numbers,
        })
    }

    /// The text of `lines`, counted from 0, with their line ends.
    fn lines(&self, lines: &Range<usize>) -> &'t str {
        let end_of = |line: Option<usize>| {
            let end = line.and_then(|line| self.ends.get(line));
            end.copied().unwrap_or_default()
        };
        let start = end_of(lines.start.checked_sub(1));
        let end = end_of(lines.end.checked_sub(1)).max(start);
        self.text.get(start..end).unwrap_or_default()
    }
}

/// The parts of a merge, as they are put together.
#[derive(Default)]
struct Woven {
    hunks: Vec<Hunk>,
}

impl Woven {
    /// Walks the base from its first line to its last, run by run of the
    /// sides' changes, and adds every part of the merge.
    fn weave(
        &mut self,
        base: &Read<'_>,
        ours: &Read<'_>,
        theirs: &Read<'_>,
        ours_changes: &[Change],
        theirs_changes: &[Change],
    ) {
        // How many lines of the base and of each side are behind the walk.
        // Between two runs the three texts have the same lines.
        let (mut at, mut ours_at, mut theirs_at) = (0_usize, 0_usize, 0_usize);
        for run in runs(ours_changes, theirs_changes) {
            let kept = run.base.start.saturating_sub(at);
            self.clean(ours.lines(&(ours_at..ours_at.saturating_add(kept))));
            ours_at = ours_at.saturating_add(kept);
            theirs_at = theirs_at.saturating_add(kept);
            let mine = ours_at..side_end(ours_at, &run.base, run.ours);
            let yours = theirs_at..side_end(theirs_at, &run.base, run.theirs);
            (ours_at, theirs_at) = (mine.end, yours.end);
            at = run.base.end;
            let same = ours.numbers.get(mine.clone()) == theirs.numbers.get(yours.clone());
            match (run.ours, run.theirs) {
                (_, None) => self.clean(ours.lines(&mine)),
                (None, Some(_)) => self.clean(theirs.lines(&yours)),
                (Some(_), Some(_)) if same => self.clean(ours.lines(&mine)),
                (Some(_), Some(_)) => self.hunks.push(Hunk::Conflict {
                    base: base.lines(&run.base).to_owned(),
                    ours: ours.lines(&mine).to_owned(),
                    theirs: theirs.lines(&yours).to_owned(),
                }),
            }
        }
        self.clean(ours.lines(&(ours_at..ours.numbers.len())));
    }

    /// Adds `text` as settled, to the settled part before it where there is
    /// one.
    fn clean(&mut self, text: &str) {
        match self.hunks.last_mut() {
            _ if text.is_empty() => {}
            Some(Hunk::Clean(settled)) => settled.push_str(text),
            _ => self.hunks.push(Hunk::Clean(text.to_owned())),
        }
    }
}

/// Lines of the base that a side changed, or that both did with no line
/// both kept between their changes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Run<'c> {
    /// The lines of the base, counted from 0.
    base: Range<usize>,
    /// The last change ours has among them, where it has one.
    ours: Option<&'c Change>,
    /// The last change theirs has among them, where it has one.
    theirs: Option<&'c Change>,
}

impl<'c> Run<'c> {
    /// The run of `change` alone, which `side` made.
    fn of(side: Side, change: &'c Change) -> Self {
        let mut run = Self {
            base: change.base.clone(),
            ours: None,
            theirs: None,
        };
        run.take(side, change);
        run
    }

    /// Takes in `change`, the next that `side` made: the run ends where the
    /// change does, where that is further on.
    fn take(&mut self, side: Side, change: &'c Change) {
        self.base.end = self.base.end.max(change.base.end);
        match side {
            Side::Ours => self.ours = Some(change),
            Side::Theirs => self.theirs = Some(change),
        }
    }
}

/// Every run of the two sides' changes, in the order of the base.
///
/// The changes of both sides are read in the order they start in the base,
/// and a change that starts within the run before it, or right where that
/// run ends, is of that run: no line both sides kept is between them. Any
/// other starts a run of its own.
fn runs<'c>(ours: &'c [Change], theirs: &'c [Change]) -> Vec<Run<'c>> {
    let ours = ours.iter().map(|change| (Side::Ours, change));
    let theirs = theirs.iter().map(|change| (Side::Theirs, change));
    let mut coming: Vec<(Side, &Change)> = ours.chain(theirs).collect();
    // Each side's changes are in the order of the base as they come, and
    // the sort keeps that order, with ours before theirs where two start
    // at one line.
    coming.sort_by_key(|(_, change)| change.base.start);
    let mut found: Vec<Run<'c>> = Vec::new();
    for (side, change) in coming {
        match found.last_mut() {
            Some(run) if change.base.start <= run.base.end => run.take(side, change),
            _ => found.push(Run::of(side, change)),
        }
    }
    found
}

/// Where a run of the lines `run` of the base ends in a side that has
/// `behind` lines before it: past the side's lines of the last change
/// `last` it has in the run, and the lines of the base it keeps after
/// that, or past as many lines as the run has where it has no change.
fn side_end(behind: usize, run: &Range<usize>, last: Option<&Change>) -> usize {
    match last {
        Some(change) => change
            .side
            .end
            .saturating_add(run.end.saturating_sub(change.base.end)),
        None => behind.saturating_add(run.end.saturating_sub(run.start)),
    }
}

#[cfg(test)]
mod tests;
