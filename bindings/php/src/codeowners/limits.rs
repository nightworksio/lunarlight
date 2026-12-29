//! `Lunarlight\Codeowners\Limits`: how much of a file and of a path is
//! read.

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;

use crate::number::{limit, whole};

/// How much of a CODEOWNERS file is read, and how long a path may be.
///
/// Anyone who can push to a branch writes its CODEOWNERS file, so it is
/// read as a stranger's text. A file past its bytes or its lines is refused
/// whole, since a part read under "the last match wins" can give a path
/// owners the forge does not; a line past a line's bounds is skipped. Each
/// setting answers new limits.
#[php_class]
#[php(name = "Lunarlight\\Codeowners\\Limits")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Limits(lunarlight_codeowners::Limits);

#[php_impl]
impl Limits {
    /// The most bytes of a file that are read, unless the limits say
    /// otherwise: 3 MiB, as GitHub reads.
    const MOST_BYTES: i64 = 3 << 20;

    /// The most lines of a file that are read, unless the limits say
    /// otherwise.
    const MOST_LINES: i64 = 4000;

    /// The most bytes of a line that are read, unless the limits say
    /// otherwise.
    const MOST_LINE_BYTES: i64 = 4096;

    /// The most bytes of a line's pattern that are read, unless the limits
    /// say otherwise.
    const MOST_PATTERN_BYTES: i64 = 4096;

    /// The most owners a line names, unless the limits say otherwise.
    const MOST_OWNERS: i64 = 100;

    /// The most bytes of a path whose owners are asked for, unless the
    /// limits say otherwise.
    const MOST_PATH_BYTES: i64 = 4096;

    /// The most bytes one Forgejo line's expression compiles to, unless the
    /// limits say otherwise: 256 KiB.
    const MOST_COMPILED_LINE: i64 = 256 << 10;

    /// The most bytes a Forgejo file's expressions compile to together,
    /// unless the limits say otherwise: 16 MiB.
    const MOST_COMPILED: i64 = 16 << 20;

    /// The reader's own limits, each its `MOST_` constant.
    pub fn __construct() -> Self {
        Self(lunarlight_codeowners::Limits::new())
    }

    /// The same limits, refusing a file of more than `bytes` bytes.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.bytes(limit(bytes)?)))
    }

    /// The same limits, refusing a file of more than `lines` lines.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `lines` is below 0.
    pub fn lines(&self, lines: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.lines(limit(lines)?)))
    }

    /// The same limits, skipping a line longer than `bytes`, its line end
    /// left out.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn line_bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.line_bytes(limit(bytes)?)))
    }

    /// The same limits, skipping a line whose pattern is longer than
    /// `bytes`, counted as `Rule::$pattern` gives it.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn pattern_bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.pattern_bytes(limit(bytes)?)))
    }

    /// The same limits, skipping a line that names more than `owners`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `owners` is below 0.
    pub fn owners(&self, owners: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.owners(limit(owners)?)))
    }

    /// The same limits, refusing a path longer than `bytes`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn path_bytes(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.path_bytes(limit(bytes)?)))
    }

    /// The same limits, skipping a Forgejo line whose expression compiles
    /// to more than `bytes`.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn compiled_line(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.compiled_line(limit(bytes)?)))
    }

    /// The same limits, refusing a Forgejo file whose expressions compile
    /// to more than `bytes` together.
    ///
    /// # Errors
    ///
    /// A `ValueError` where `bytes` is below 0.
    pub fn compiled(&self, bytes: i64) -> Result<Self, PhpException> {
        Ok(Self(self.0.compiled(limit(bytes)?)))
    }

    /// The most bytes of a file that are read.
    pub fn most_bytes(&self) -> i64 {
        whole(self.0.most_bytes())
    }

    /// The most lines of a file that are read.
    pub fn most_lines(&self) -> i64 {
        whole(self.0.most_lines())
    }

    /// The most bytes of a line that is read.
    pub fn most_line_bytes(&self) -> i64 {
        whole(self.0.most_line_bytes())
    }

    /// The most bytes of the pattern of a line that is read.
    pub fn most_pattern_bytes(&self) -> i64 {
        whole(self.0.most_pattern_bytes())
    }

    /// The most owners of a line that is read.
    pub fn most_owners(&self) -> i64 {
        whole(self.0.most_owners())
    }

    /// The most bytes of a path whose owners are asked for.
    pub fn most_path_bytes(&self) -> i64 {
        whole(self.0.most_path_bytes())
    }

    /// The most bytes one Forgejo line's expression compiles to.
    pub fn most_compiled_line(&self) -> i64 {
        whole(self.0.most_compiled_line())
    }

    /// The most bytes a Forgejo file's expressions compile to together.
    pub fn most_compiled(&self) -> i64 {
        whole(self.0.most_compiled())
    }
}

impl Limits {
    /// The limits PHP handed over, or the reader's own where it handed none.
    pub(super) fn or_own(limits: Option<&Self>) -> lunarlight_codeowners::Limits {
        limits.map_or_else(lunarlight_codeowners::Limits::new, |limits| limits.0)
    }
}
