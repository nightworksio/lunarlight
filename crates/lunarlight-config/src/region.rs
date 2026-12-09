//! A region of a file somebody else owns, which the caller writes and owns.
//!
//! Some wiring has no file of its own to go in. A proxy reads one
//! configuration file and a dashboard another, and a service that should be
//! reachable through one and listed on the other has to be written *into*
//! those files rather than beside them. The file is not the caller's to
//! rewrite, but the region is. It is marked out by a line before and a line
//! after, both naming whose it is. Everything between them is what the
//! caller wrote, and nothing outside them is touched.
//!
//! **The marks are the contract.** Which lines are the caller's is decided
//! by finding both of them exactly as they were written. A region whose
//! marks were edited or removed is not found at all, and that is the safe
//! answer: what to take out can no longer be told apart from what somebody
//! else wrote, so nothing is taken out. The same goes for a region whose
//! body was edited, which is found but is no longer what was written; the
//! caller compares it with what it wrote.
//!
//! Nothing here touches a disk. It is text in and text out, so every
//! arrangement can be put in front of a test without a file under it. A
//! line ends at `\n`, a `\r` before which is part of its end, and a line a
//! region adds is written with the line end of the file's first line.

use std::collections::{HashMap, HashSet};
use std::fmt;

use crate::lined::{breaks, line_end, lines};
use crate::{Error, Kind, Limits};

/// The marks of the caller's regions: the start of the line that opens one
/// and of the line that closes one, each followed by the owner's name, and
/// what the opening line says after the name.
///
/// Each mark is a comment in the files it is used for, such as
/// `# >>> app: ` and `# <<< app: `, and the note says to a person who has
/// never heard of the caller what they are looking at.
#[derive(Clone, PartialEq, Eq)]
pub struct Regions {
    opens: String,
    closes: String,
    note: String,
    limits: Limits,
}

impl fmt::Debug for Regions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Regions")
            .field("opens", &self.opens)
            .field("closes", &self.closes)
            .field("note", &self.note)
            .finish_non_exhaustive()
    }
}

/// A line that is one of the marks, and the owner it names.
enum Mark<'t> {
    Opens(&'t str),
    Closes(&'t str),
}

/// One region found intact in a file.
struct Found<'t> {
    owner: &'t str,
    /// Where its lines begin, the blank line [`Regions::put`] sets it apart
    /// with among them where it has one.
    start: usize,
    /// Where they end, past the closing line's end.
    end: usize,
    /// What stands between the two marks.
    body: &'t str,
}

impl Regions {
    /// The regions whose opening line starts with `opens` and whose closing
    /// line starts with `closes`, each then naming the owner.
    ///
    /// # Errors
    ///
    /// [`Kind::Marks`] where either is empty or holds a line end, or one
    /// starts the other, so that a line could be read as either.
    pub fn new(opens: &str, closes: &str) -> Result<Self, Error> {
        let apart = !opens.starts_with(closes) && !closes.starts_with(opens);
        if opens.trim().is_empty()
            || closes.trim().is_empty()
            || breaks(opens)
            || breaks(closes)
            || !apart
        {
            return Err(Error::asked(Kind::Marks));
        }
        Ok(Self {
            opens: opens.to_owned(),
            closes: closes.to_owned(),
            note: String::new(),
            limits: Limits::new(),
        })
    }

    /// With the files [`put`](Self::put) and [`carried`](Self::carried)
    /// read and write bounded by `limits`, [`Limits::new`] unless set.
    #[must_use]
    pub const fn limits(mut self, limits: Limits) -> Self {
        self.limits = limits;
        self
    }

    /// With `note` after the owner's name on the opening line, such as
    /// ` (written by app; an edit inside stops app taking it out)`.
    ///
    /// # Errors
    ///
    /// [`Kind::Marks`] where it holds a line end.
    pub fn noting(self, note: &str) -> Result<Self, Error> {
        if breaks(note) {
            return Err(Error::asked(Kind::Marks));
        }
        Ok(Self {
            note: note.to_owned(),
            ..self
        })
    }

    /// The line that opens `owner`'s region.
    #[must_use]
    pub fn opening(&self, owner: &str) -> String {
        format!("{}{owner}{}", self.opens, self.note)
    }

    /// The line that closes `owner`'s region.
    #[must_use]
    pub fn closing(&self, owner: &str) -> String {
        format!("{}{owner}", self.closes)
    }

    /// What `owner`'s region holds, where `text` has one intact.
    #[must_use]
    pub fn within<'t>(&self, text: &'t str, owner: &str) -> Option<&'t str> {
        self.found(text)
            .into_iter()
            .find(|found| found.owner == owner)
            .map(|found| found.body)
    }

    /// The owner of every region `text` holds intact, in the order they
    /// stand.
    #[must_use]
    pub fn owners<'t>(&self, text: &'t str) -> Vec<&'t str> {
        self.found(text)
            .into_iter()
            .map(|found| found.owner)
            .collect()
    }

    /// Whether `text` holds a line that opens a region, intact or not,
    /// which makes what belongs in it depend on the copy on disk.
    #[must_use]
    pub fn holds(&self, text: &str) -> bool {
        text.split('\n').any(|line| line.starts_with(&self.opens))
    }

    /// `text` with `owner`'s region taken out, where it has one intact.
    ///
    /// Exactly the lines [`put`](Self::put) added: taking out a region that
    /// was put into a file ending in a line end gives back that file byte
    /// for byte.
    #[must_use]
    pub fn without(&self, text: &str, owner: &str) -> Option<String> {
        self.found(text)
            .into_iter()
            .find(|found| found.owner == owner)
            .map(|found| {
                let before = text.get(..found.start).unwrap_or_default();
                let after = text.get(found.end..).unwrap_or_default();
                format!("{before}{after}")
            })
    }

    /// `text` with `owner`'s region holding `body`, set apart at the end of
    /// the file by a blank line.
    ///
    /// Every region the file already holds for that owner is taken out
    /// first, so there is only ever one: each found intact, and each that
    /// taking one out leaves intact, as an opening line whose region held
    /// another of the owner's then stands right before a closing line of
    /// its owner. At the end rather than anywhere else, because the end is
    /// the one place in a file that nobody else's line depends on being
    /// next to.
    ///
    /// # Errors
    ///
    /// [`Kind::LineBreak`] where the owner holds a line end, or is empty
    /// ([`Kind::Key`]), and [`Kind::Body`] where a line of the body starts
    /// as one of the marks, which would end the region early or open
    /// another inside it; [`Kind::TooLarge`] and [`Kind::TooManyLines`]
    /// for a file past the [`limits`](Self::limits), or one the region
    /// would make so.
    pub fn put(&self, text: &str, owner: &str, body: &str) -> Result<String, Error> {
        if breaks(owner) {
            return Err(Error::asked(Kind::LineBreak));
        }
        if owner.is_empty() {
            return Err(Error::asked(Kind::Key));
        }
        lines(text, self.limits)?;
        let end = line_end(text);
        let mut written = self.cleared(text, |named| named == owner);
        self.append(&mut written, owner, body, end)?;
        lines(&written, self.limits)?;
        Ok(written)
    }

    /// `written` with `owner`'s region holding `body` after it, set apart
    /// from what is above it by one blank line, where anything is above it.
    ///
    /// # Errors
    ///
    /// [`Kind::Body`] where a line of the body starts as one of the marks.
    fn append(
        &self,
        written: &mut String,
        owner: &str,
        body: &str,
        end: &str,
    ) -> Result<(), Error> {
        let marked = body
            .split('\n')
            .any(|line| line.starts_with(&self.opens) || line.starts_with(&self.closes));
        if marked {
            return Err(Error::asked(Kind::Body));
        }
        if !written.is_empty() {
            if !written.ends_with('\n') {
                written.push_str(end);
            }
            written.push_str(end);
        }
        written.push_str(&self.opening(owner));
        written.push_str(end);
        written.push_str(body);
        if !body.is_empty() && !body.ends_with('\n') {
            written.push_str(end);
        }
        written.push_str(&self.closing(owner));
        written.push_str(end);
        Ok(())
    }

    /// `text` with every region of an owner `owns` names taken out, in one
    /// pass.
    ///
    /// Taking out the first region found and looking again until none is
    /// left gives this answer too, as each region taken out is two marks
    /// with none between them, which no other region taken out changes. So
    /// each mark kept is held on a stack: a closing line of such an owner
    /// takes out the region that the opening line of that owner on top of
    /// the stack starts,
    /// and is kept itself where any other mark is on top. What stands
    /// before a region's opening line, which says whether the blank line
    /// before it goes with it, is what is kept by then.
    fn cleared<'t>(&self, text: &'t str, owns: impl Fn(&str) -> bool) -> String {
        let mut kept = String::with_capacity(text.len());
        // Each mark kept: the owner an opening line names, where `owns`
        // names it, and where its region starts, or nothing for any other.
        let mut marks: Vec<Option<(&'t str, usize)>> = Vec::new();
        for line in text.split_inclusive('\n') {
            match self.mark(line) {
                Some(Mark::Opens(named)) => {
                    marks.push(owns(named).then(|| (named, set_apart(&kept))));
                }
                Some(Mark::Closes(named)) => {
                    if let Some(&Some((opened, start))) = marks.last()
                        && opened == named
                    {
                        marks.pop();
                        kept.truncate(start);
                        continue;
                    }
                    marks.push(None);
                }
                None => {}
            }
            kept.push_str(line);
        }
        kept
    }

    /// The mark `line` is, its line end left out, and the owner it names.
    fn mark<'t>(&self, line: &'t str) -> Option<Mark<'t>> {
        let bare = line
            .strip_suffix('\n')
            .map_or(line, |bare| bare.strip_suffix('\r').unwrap_or(bare));
        if let Some(owner) = bare
            .strip_prefix(&self.opens)
            .and_then(|rest| rest.strip_suffix(&self.note))
        {
            return Some(Mark::Opens(owner));
        }
        bare.strip_prefix(&self.closes).map(Mark::Closes)
    }

    /// `desired` with every region `on_disk` holds intact carried into it,
    /// in order.
    ///
    /// For the pass that writes a file the caller ships. What it intends
    /// for such a file is the shipped content, and a region written into
    /// that file since is the caller's intent too. Leaving the regions out
    /// would have the next pass read the file as out of date and write the
    /// shipped copy over them.
    ///
    /// Every region of an owner the file on disk has one of is taken out of
    /// `desired` first, in one pass, and each owner's last region on disk
    /// is written at the end, in the order those stand, each set apart by a
    /// blank line and written with the line end of `desired`'s first line.
    ///
    /// # Errors
    ///
    /// [`Kind::TooLarge`] and [`Kind::TooManyLines`] for either file past
    /// the [`limits`](Self::limits), or one the regions would make so, and
    /// [`Kind::Body`] for a body read intact with a line that starts as an
    /// opening mark without its note.
    pub fn carried(&self, on_disk: &str, desired: &str) -> Result<String, Error> {
        lines(on_disk, self.limits)?;
        lines(desired, self.limits)?;
        let found = self.found(on_disk);
        let last: HashMap<&str, usize> = found
            .iter()
            .enumerate()
            .map(|(index, region)| (region.owner, index))
            .collect();
        let owners: HashSet<&str> = last.keys().copied().collect();
        let end = line_end(desired);
        let mut written = self.cleared(desired, |named| owners.contains(named));
        for (index, region) in found.iter().enumerate() {
            if last.get(region.owner) == Some(&index) {
                self.append(&mut written, region.owner, region.body, end)?;
            }
        }
        lines(&written, self.limits)?;
        Ok(written)
    }

    /// Every region in `text` whose two marks are both intact, in the order
    /// they stand.
    ///
    /// A mark with no partner is not a region. An opening line pairs with
    /// the mark after it alone: where that is a closing line that names
    /// the same owner, the two are a region. A closing line ends what any
    /// opening line before it opened, whatever owner it names, and a second
    /// opening line takes the first one's place, which means the first
    /// one's region was edited. Either way the half-region is left out,
    /// which leaves it to whoever edited it.
    fn found<'t>(&self, text: &'t str) -> Vec<Found<'t>> {
        let mut found = Vec::new();
        let mut open: Option<(&'t str, usize, usize)> = None;
        let mut at = 0_usize;
        for line in text.split_inclusive('\n') {
            let next = at.saturating_add(line.len());
            match self.mark(line) {
                Some(Mark::Opens(owner)) => {
                    let before = text.get(..at).unwrap_or_default();
                    open = Some((owner, set_apart(before), next));
                }
                Some(Mark::Closes(owner)) => {
                    if let Some((opened, start, body)) = open.take()
                        && opened == owner
                    {
                        let body = text.get(body..at).unwrap_or_default();
                        found.push(Found {
                            owner,
                            start,
                            end: next,
                            body,
                        });
                    }
                }
                None => {}
            }
            at = next;
        }
        found
    }
}

/// Where a region whose opening line comes straight after `before` starts:
/// on the blank line before it, where [`Regions::put`] set it apart with
/// one, as that line is part of what taking it out takes. A blank line
/// that starts the file is not one put wrote.
fn set_apart(before: &str) -> usize {
    let blank = before
        .strip_suffix("\r\n")
        .or_else(|| before.strip_suffix('\n'));
    match blank {
        Some(rest) if rest.ends_with('\n') => rest.len(),
        _ => before.len(),
    }
}

#[cfg(test)]
mod tests;
