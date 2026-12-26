//! `Lunarlight\Merge\TextMerge`, the `Limits` it merges within, and the
//! `Hunk`s it is made of.

use ext_php_rs::binary_slice::BinarySlice;
use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use lunarlight_merge::{Markers, TextOptions, merge_text};

use super::MergeError;
use crate::number::{limit, whole};

/// How much a merge of texts takes on: the lines of one text, and the
/// lines by which a side differs from the base. Past one, the texts are
/// refused, and nothing coarser is tried in their place.
#[php_class]
#[php(name = "Lunarlight\\Merge\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(lunarlight_merge::Limits);

#[php_impl]
impl Limits {
    /// The merge's own limits, which a file a person wrote fits.
    pub fn __construct() -> Self {
        Self(lunarlight_merge::Limits::new())
    }

    /// The same limits, merging texts of at most `lines` lines each.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn lines(&self, lines: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.lines(limit(lines)?)))
    }

    /// The same limits, merging a side that differs from the base by at
    /// most `edits` lines: those of the base it leaves out and those it
    /// puts in, counted together.
    ///
    /// # Errors
    ///
    /// A `ValueError` where it is below 0.
    pub fn edits(&self, edits: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.edits(limit(edits)?)))
    }

    /// The most lines of one text.
    pub fn most_lines(&self) -> i64 {
        whole(self.0.most_lines())
    }

    /// The most lines a side may differ from the base by.
    pub fn most_edits(&self) -> i64 {
        whole(self.0.most_edits())
    }
}

/// Three texts merged: the parts that are settled, and the parts the sides
/// disagree on. Its parts are behind `hunks()`, as a text may hold what its
/// owner keeps to themselves. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Merge\\TextMerge")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct TextMerge(lunarlight_merge::TextMerge);

#[php_impl]
impl TextMerge {
    /// What opens a conflict, before ours' lines.
    const MARKER_OURS: &str = lunarlight_merge::MARKER_OURS;
    /// What opens the base's lines of a conflict, where they are written.
    const MARKER_BASE: &str = lunarlight_merge::MARKER_BASE;
    /// What parts ours' lines of a conflict, or the base's, from theirs'.
    const MARKER_THEIRS: &str = lunarlight_merge::MARKER_THEIRS;
    /// What closes a conflict, after theirs' lines.
    const MARKER_END: &str = lunarlight_merge::MARKER_END;

    /// `ours` and `theirs` merged over `base`, the text both started from,
    /// line by line, within `limits` or the merge's own.
    ///
    /// # Errors
    ///
    /// A `MergeError` where a text has more lines, or a side differs from
    /// the base by more lines, than the limits take.
    #[php(sensitive(base, ours, theirs))]
    pub fn of(
        base: BinarySlice<u8>,
        ours: BinarySlice<u8>,
        theirs: BinarySlice<u8>,
        limits: Option<&Limits>,
    ) -> Result<Self, PhpException> {
        let limits = limits.map_or_else(lunarlight_merge::Limits::new, |limits| limits.0);
        let base = String::from_utf8_lossy(base.into());
        let ours = String::from_utf8_lossy(ours.into());
        let theirs = String::from_utf8_lossy(theirs.into());
        merge_text(&base, &ours, &theirs, &TextOptions::new().limits(limits))
            .map(Self)
            .map_err(|error| MergeError::thrown(&error))
    }

    /// Whether every part is settled, so that the parts are the merged
    /// text.
    #[php(getter)]
    pub fn get_clean(&self) -> bool {
        self.0.clean
    }

    /// Its parts, in the order of the text.
    pub fn hunks(&self) -> Vec<Hunk> {
        self.0.hunks.iter().cloned().map(Hunk).collect()
    }

    /// The merged text, or `null` where a part of it is a conflict.
    pub fn text(&self) -> Option<String> {
        self.0.text()
    }

    /// The merged text with each conflict written between markers, as
    /// `git` writes one: ours' lines after `<<<<<<<` and `ours`, theirs'
    /// after `=======`, and `>>>>>>>` and `theirs` after them. A label is
    /// one line, and an empty one is a marker alone.
    pub fn written(&self, ours: BinarySlice<u8>, theirs: BinarySlice<u8>) -> String {
        self.0.written(&labels(ours.into(), theirs.into()))
    }

    /// The same, with the base's lines of each conflict written between
    /// ours' and theirs', after `|||||||` and `base`: what a reader needs
    /// to see which side changed what.
    pub fn written_with_base(
        &self,
        ours: BinarySlice<u8>,
        base: BinarySlice<u8>,
        theirs: BinarySlice<u8>,
    ) -> String {
        let base: &[u8] = base.into();
        let markers = labels(ours.into(), theirs.into()).base(&String::from_utf8_lossy(base));
        self.0.written(&markers)
    }
}

/// The markers that carry the labels `ours` and `theirs`.
fn labels(ours: &[u8], theirs: &[u8]) -> Markers {
    Markers::new(
        &String::from_utf8_lossy(ours),
        &String::from_utf8_lossy(theirs),
    )
}

/// A part of a merged text, its lines as they were written, line ends and
/// all: settled, or a conflict as the base, ours and theirs each have it.
/// Its lines are behind methods. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Merge\\Hunk")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Hunk(lunarlight_merge::Hunk);

#[php_impl]
impl Hunk {
    /// Whether it is settled.
    #[php(getter)]
    pub fn get_clean(&self) -> bool {
        self.0.is_clean()
    }

    /// Its lines where it is settled, and `null` where it is a conflict.
    pub fn text(&self) -> Option<String> {
        match &self.0 {
            lunarlight_merge::Hunk::Clean(text) => Some(text.clone()),
            lunarlight_merge::Hunk::Conflict { .. } => None,
        }
    }

    /// The base's lines of a conflict, and `null` where it is settled.
    pub fn base(&self) -> Option<String> {
        match &self.0 {
            lunarlight_merge::Hunk::Conflict { base, .. } => Some(base.clone()),
            lunarlight_merge::Hunk::Clean(_) => None,
        }
    }

    /// Ours' lines of a conflict, and `null` where it is settled.
    pub fn ours(&self) -> Option<String> {
        match &self.0 {
            lunarlight_merge::Hunk::Conflict { ours, .. } => Some(ours.clone()),
            lunarlight_merge::Hunk::Clean(_) => None,
        }
    }

    /// Theirs' lines of a conflict, and `null` where it is settled.
    pub fn theirs(&self) -> Option<String> {
        match &self.0 {
            lunarlight_merge::Hunk::Conflict { theirs, .. } => Some(theirs.clone()),
            lunarlight_merge::Hunk::Clean(_) => None,
        }
    }
}
