//! `Lunarlight\Glob\Glob`: a glob, read once and matched against paths.

use std::sync::Arc;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::types::{ZendHashTable, Zval};

use super::{Candidate, Captures, GlobError, Options};
use crate::asked::Asked;
use crate::failure;
use crate::number::whole;

/// A pattern over paths: `*` is any run of characters within a segment,
/// `?` any one character of a segment, and a segment that is `**` alone
/// any number of segments, as gitignore reads them. Nothing else is read
/// unless its `Options` ask for classes, escapes or named slots, so a glob
/// means the same to every reader. A path is matched whole and as it is
/// written: case counts, a leading `.` is a character like any other, and
/// nothing is normalised. Matching takes time in proportion to the glob's
/// length times the path's, whatever the glob holds.
#[php_class]
#[php(name = "Lunarlight\\Glob\\Glob")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
pub struct Glob(Arc<lunarlight_glob::Glob>);

#[php_impl]
impl Glob {
    /// `text`, read with `options`, or as a path glob where none are given.
    ///
    /// # Errors
    ///
    /// A `GlobError` where `text` is longer than the options' limits take,
    /// leaves its root where it is confined, or, read strictly, holds a
    /// class or a slot written wrongly.
    pub fn __construct(text: &str, options: Option<&Options>) -> Result<Self, PhpException> {
        let options = options.map_or_else(lunarlight_glob::Options::new, |options| options.0);
        lunarlight_glob::Glob::with(text, options)
            .map(|glob| Self(Arc::new(glob)))
            .map_err(GlobError::thrown)
    }

    /// Whether the whole of `path` matches. A confined glob matches no path
    /// that leaves its root.
    pub fn matches(&self, path: &str) -> bool {
        self.0.matches(path)
    }

    /// Whether a path that begins with `beginning`, or is it, could match.
    /// A walk of a directory asks it of each directory with a `/` after it,
    /// and passes over one that leads to no path the glob matches. It errs
    /// towards saying that one could.
    pub fn could_match(&self, beginning: &str) -> bool {
        self.0.could_match(beginning)
    }

    /// What each wildcard took of `path`, where the whole of it matches,
    /// each, the first first, taking as little as the rest of the glob
    /// lets it; or `null`. Where `accepts` is given, each named slot takes
    /// only a text it answers `true` for, asked with a `Candidate`: it is
    /// asked at most once for each slot and each text the slot may take,
    /// and never of a word.
    ///
    /// # Errors
    ///
    /// A `TypeError` where `accepts` is not callable or answers other than
    /// a bool, and whatever `accepts` throws.
    pub fn captures(
        &self,
        path: &str,
        accepts: Option<&Zval>,
    ) -> Result<Option<Captures>, PhpException> {
        let accepts = accepts.filter(|accepts| !accepts.is_null());
        let asked = accepts
            .map(|accepts| Asked::of(accepts, "a glob's predicate is a callable"))
            .transpose()?;
        // The path each candidate is of, and each answer in turn, which the
        // captures are read back by. With no predicate a slot takes any text.
        let candidates_of: Arc<str> = Arc::from(path);
        let mut answers = Vec::new();
        let found = self.0.captures_with(path, |candidate| {
            let Some(asked) = &asked else {
                return true;
            };
            let candidate = Candidate::of(&candidates_of, candidate);
            let accepted = asked.ask(&candidate, Zval::bool, "a glob's predicate answers a bool");
            answers.push(accepted);
            accepted
        });
        let found = match asked {
            Some(asked) => asked.answered(found)?,
            None => found,
        };
        Ok(found.map(|found| Captures::of(&self.0, path, &found, answers)))
    }

    /// The path this glob matches whose wildcards take what `captures`
    /// took, each named slot in `values` taking the value given for its
    /// name instead: `docs/{locale}/**`, filled from what it took of
    /// `docs/en/a/b.md` with `locale` as `nl`, is `docs/nl/a/b.md`. The
    /// wildcard at each place takes the text of the capture at the same
    /// place, so what another glob with its wildcards in the same order
    /// took writes a path for this one, and where there are fewer, a `*`,
    /// a deep segment or a slot left without one takes nothing.
    ///
    /// # Errors
    ///
    /// A `GlobError` at the first wildcard that cannot be written: of
    /// `Reason::Unfilled` for a `?`, a class or a word given no text,
    /// `Reason::Slash` for a text with a `/` given a wildcard within a
    /// segment, `Reason::SlotTooLong` for one longer than a slot takes,
    /// `Reason::Untaken` for any other text a wildcard does not take, and,
    /// where the glob is confined, why the path written leaves its root.
    /// A `TypeError` where a value is not a string.
    pub fn fill(
        &self,
        captures: &Captures,
        values: Option<&ZendHashTable>,
    ) -> Result<String, PhpException> {
        let mut given = Vec::new();
        for (name, value) in values.into_iter().flat_map(ZendHashTable::iter) {
            let written = value.str().ok_or("the value of a slot is a string");
            given.push((
                name.to_string(),
                written.map_err(failure::type_error)?.to_owned(),
            ));
        }
        let given: Vec<(&str, &str)> = given
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        captures.again(|found| self.0.fill(found, &given).map_err(GlobError::thrown))
    }

    /// Whether one path matches both globs, worked out exactly up to the
    /// limits' bound on the product of their lengths, the lower of the
    /// two, past which they are said to, the cautious answer.
    pub fn overlaps(&self, other: &Glob) -> bool {
        self.0.overlaps(&other.0)
    }

    /// The directory every path the glob matches is in: the segments
    /// before its first wildcard, or, over a name, what it spells before
    /// its first wildcard.
    pub fn base(&self) -> String {
        self.0.base().to_owned()
    }

    /// How many segments every path the glob matches has, or `null` where
    /// that is not fixed: it has a deep segment, or it is read over a name.
    pub fn depth(&self) -> Option<i64> {
        self.0.depth().map(whole)
    }

    /// Whether the glob holds no wildcard, and so matches one path alone.
    pub fn is_literal(&self) -> bool {
        self.0.is_literal()
    }

    /// How many characters every path the glob matches holds as the glob
    /// writes them: each that stands for itself, and each `/` that parts
    /// two segments but the one after a deep segment.
    pub fn literal_characters(&self) -> i64 {
        whole(self.0.literal_characters())
    }

    /// Whether `path`, read from a directory, stays in it: relative,
    /// parted by `/`, and climbing through no `..`.
    ///
    /// # Errors
    ///
    /// A `GlobError` of `Reason::Absolute`, `Reason::Backslash` or
    /// `Reason::Parent` where it does not.
    pub fn stays_below(path: &str) -> Result<(), PhpException> {
        lunarlight_glob::stays_below(path).map_err(GlobError::thrown)
    }

    /// The segments `path` keeps, where it stays in the directory it is
    /// read from: the path parted by `/`, its empty and `.` segments passed
    /// over. What is kept is held to the same rule as what was written, so
    /// `./C:x`, a place on a drive without its `.`, is refused; and what
    /// is answered, joined by `/`, is answered as itself. A path that
    /// names the directory itself, or is empty, keeps none.
    ///
    /// # Errors
    ///
    /// A `GlobError` of `Reason::Absolute`, `Reason::Backslash` or
    /// `Reason::Parent` where it leaves as it is written, and of
    /// `Reason::Absolute` where what it keeps starts with a drive.
    pub fn kept_below(path: &str) -> Result<Vec<String>, PhpException> {
        lunarlight_glob::kept_below(path)
            .map(|kept| kept.into_iter().map(str::to_owned).collect())
            .map_err(GlobError::thrown)
    }

    /// The glob as it is written.
    pub fn __to_string(&self) -> String {
        self.0.as_str().to_owned()
    }
}
