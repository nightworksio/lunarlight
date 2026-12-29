//! `Lunarlight\Glob\Limits` and `Lunarlight\Glob\Options`: how long a glob
//! may be, and how one is read.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::number::{limit, whole};

/// How long a glob may be, how long two may be that are compared, and how
/// much of a path a named slot takes.
///
/// Matching takes time in proportion to the glob's length times the
/// path's, so the bound on a glob's length is what bounds it. Comparing two
/// takes time in proportion to the product of their lengths, past whose
/// bound they are said to overlap without being compared, the cautious
/// answer. A slot's predicate is asked of each text the slot may take, up
/// to its bound.
#[php_class]
#[php(name = "Lunarlight\\Glob\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(pub(super) lunarlight_glob::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of a glob that are read, unless the limits say
    /// otherwise: the longest path Linux takes.
    const MOST_BYTES: i64 = 4096;

    /// The largest product of two globs' lengths, each in bytes and one
    /// more, that are compared, unless the limits say otherwise: that of
    /// two globs of `MOST_BYTES` each.
    const MOST_PRODUCT: i64 = 16_785_409;

    /// The most bytes a named slot takes of a path, unless the limits say
    /// otherwise: the longest name most file systems give a file.
    const MOST_SLOT: i64 = 255;

    /// The reader's own limits: `MOST_BYTES`, `MOST_PRODUCT` and
    /// `MOST_SLOT`.
    pub fn __construct() -> Self {
        Self(lunarlight_glob::Limits::new())
    }

    /// The same limits, reading a glob of at most `bytes` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, comparing two globs where the product of their
    /// lengths in bytes, each one more, is at most `product`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `product` is below 0.
    pub fn product(&self, product: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.product(limit(product)?)))
    }

    /// The same limits, a named slot taking at most `bytes` bytes of a
    /// path.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn slot(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.slot(limit(bytes)?)))
    }

    /// The most bytes of a glob.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// The largest product of two globs' lengths, each one more, that are
    /// compared.
    pub fn most_product(&self) -> i64 {
        whole(self.0.most_product())
    }

    /// The most bytes of a path a named slot takes.
    pub fn most_slot(&self) -> i64 {
        whole(self.0.most_slot())
    }
}

/// How a glob is read. `new Options()` reads a path glob: `**` as a whole
/// segment crosses directories, the glob may name a path outside its root,
/// and `[`, `\` and `{` stand for themselves. Each method answers options
/// that read one thing otherwise.
#[php_class]
#[php(name = "Lunarlight\\Glob\\Options")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Options(pub(super) lunarlight_glob::Options);

#[php_impl]
impl Options {
    /// A path glob, read within the reader's own limits.
    pub fn __construct() -> Self {
        Self(lunarlight_glob::Options::new())
    }

    /// Whether a segment that is `**` alone stands for any number of
    /// segments. Without it, `**` is a `*`, and a path matches only where
    /// it has as many segments as the glob: what a pattern over a claim
    /// such as `org/repo` wants. On by default.
    pub fn deep(&self, deep: bool) -> Self {
        Self(self.0.deep(deep))
    }

    /// Whether the glob is read over paths parted into segments by `/`, or
    /// over a name, in which `/` is a character like any other: a branch,
    /// an environment, a version. On by default.
    pub fn segments(&self, segments: bool) -> Self {
        Self(self.0.segments(segments))
    }

    /// Whether a class written wrongly is refused rather than read as
    /// `fnmatch` reads it, and, where slots are read, a slot of a form
    /// other than `word`. Off by default.
    pub fn strict(&self, strict: bool) -> Self {
        Self(self.0.strict(strict))
    }

    /// How long a glob may be.
    pub fn limits(&self, limits: &Limits) -> Self {
        Self(self.0.limits(limits.0))
    }

    /// Whether the glob is kept below its root: refused where it names a
    /// path that leaves it, and matching no path that does. Off by
    /// default.
    pub fn confined(&self, confined: bool) -> Self {
        Self(self.0.confined(confined))
    }

    /// Whether `[...]` is a class, as `fnmatch` reads one. Off by default.
    pub fn classes(&self, classes: bool) -> Self {
        Self(self.0.classes(classes))
    }

    /// Whether `?` stands for any one character of a segment, or for
    /// itself: a glob over addresses, in which `?` begins a query, or of a
    /// format whose one wildcard is `*` has no such wildcard. On by default.
    pub fn questions(&self, questions: bool) -> Self {
        Self(self.0.questions(questions))
    }

    /// Whether a `\` takes the character after it as itself. Off by
    /// default.
    pub fn escapes(&self, escapes: bool) -> Self {
        Self(self.0.escapes(escapes))
    }

    /// Whether `{name}` is a named slot, and `{name:word}` a word. Off by
    /// default.
    pub fn slots(&self, slots: bool) -> Self {
        Self(self.0.slots(slots))
    }
}
