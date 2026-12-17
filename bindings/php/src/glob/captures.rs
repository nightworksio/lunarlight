//! `Lunarlight\Glob\Captures`, each `Capture` in it and the `Wildcard`
//! that took it, and the `Candidate` a predicate is asked of.

use std::sync::Arc;

use ext_php_rs::flags::ClassFlags;
use ext_php_rs::prelude::*;
use ext_php_rs::zend::ce;

use crate::failure;
use crate::number::whole;
use crate::thrown::made_by_factories;

/// What a wildcard of a glob is, by the name it has in every language. An
/// object PHP makes with no constructor holds the first, which PHP never
/// makes of a final class of an extension.
#[php_enum]
#[php(name = "Lunarlight\\Glob\\Wildcard")]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Wildcard {
    /// `*`, a run of stars, and `**` where it is no deep segment.
    #[default]
    #[php(value = "star")]
    Star,
    /// `?`.
    #[php(value = "one")]
    One,
    /// A class, such as `[a-z]`: PHP names no case `Class`, the name of a
    /// class itself.
    #[php(value = "class")]
    CharacterClass,
    /// A deep segment, `**` alone, whose text for `**/` holds the `/`
    /// after each segment it took.
    #[php(value = "deep")]
    Deep,
    /// A named slot, `{name}`, or a word, `{name:word}`.
    #[php(value = "slot")]
    Slot,
}

/// What one wildcard of a glob took of a path, and where. Only the
/// extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Glob\\Capture")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct Capture {
    wildcard: Wildcard,
    name: Option<String>,
    text: String,
    start: usize,
}

#[php_impl]
impl Capture {
    /// The wildcard that took it.
    #[php(getter)]
    pub fn get_wildcard(&self) -> Wildcard {
        self.wildcard
    }

    /// The name of the slot that took it, for `Wildcard::Slot` alone.
    #[php(getter)]
    pub fn get_name(&self) -> Option<String> {
        self.name.clone()
    }

    /// What it took, which may be nothing.
    #[php(getter)]
    pub fn get_text(&self) -> String {
        self.text.clone()
    }

    /// Where in the path what it took starts, in bytes.
    #[php(getter)]
    pub fn get_start(&self) -> i64 {
        whole(self.start)
    }

    /// Where in the path what it took ends, in bytes.
    #[php(getter)]
    pub fn get_end(&self) -> i64 {
        whole(self.start.saturating_add(self.text.len()))
    }
}

impl Capture {
    /// The crate's capture. A wildcard the crate adds that PHP has no case
    /// for yet is said as a star, which takes what any wildcard within a
    /// segment takes.
    fn of(capture: lunarlight_glob::Capture<'_>) -> Self {
        let (wildcard, name) = match capture.wildcard() {
            lunarlight_glob::Wildcard::One => (Wildcard::One, None),
            lunarlight_glob::Wildcard::Class => (Wildcard::CharacterClass, None),
            lunarlight_glob::Wildcard::Deep => (Wildcard::Deep, None),
            lunarlight_glob::Wildcard::Slot(name) => (Wildcard::Slot, Some(name.to_owned())),
            _ => (Wildcard::Star, None),
        };
        Self {
            wildcard,
            name,
            text: capture.as_str().to_owned(),
            start: capture.range().start,
        }
    }
}

/// What each wildcard of a glob took of a path it matches, in the order
/// the glob writes them. Only the extension makes one.
///
/// It keeps the glob and the path, and what a predicate answered each time
/// it was asked, so that `Glob::fill()` reads what was taken again as it
/// was taken, without asking the predicate again.
#[php_class]
#[php(name = "Lunarlight\\Glob\\Captures")]
#[php(implements(ce = ce::countable, stub = "\\Countable"))]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Default)]
pub struct Captures {
    glob: Option<Arc<lunarlight_glob::Glob>>,
    path: String,
    answers: Vec<bool>,
    taken: Vec<Capture>,
}

#[php_impl]
impl Captures {
    /// How many wildcards the glob has.
    pub fn count(&self) -> i64 {
        whole(self.taken.len())
    }

    /// What the wildcard at `at` took, the first at 0, or `null` where the
    /// glob has no wildcard there.
    pub fn get(&self, at: i64) -> Option<Capture> {
        let at = usize::try_from(at).ok()?;
        self.taken.get(at).cloned()
    }

    /// What each wildcard took, the first first.
    pub fn all(&self) -> Vec<Capture> {
        self.taken.clone()
    }

    /// What the first slot named `name` took, or `null` where no slot has
    /// that name.
    pub fn named(&self, name: &str) -> Option<String> {
        let named = |capture: &&Capture| capture.name.as_deref() == Some(name);
        let found = self.taken.iter().find(named);
        found.map(|capture| capture.text.clone())
    }
}

impl Captures {
    /// What `glob` took of `path`, as `found` holds it, where its predicate
    /// answered `answers` in turn.
    pub(super) fn of(
        glob: &Arc<lunarlight_glob::Glob>,
        path: &str,
        found: &lunarlight_glob::Captures<'_>,
        answers: Vec<bool>,
    ) -> Self {
        Self {
            glob: Some(Arc::clone(glob)),
            path: path.to_owned(),
            answers,
            taken: found.iter().map(Capture::of).collect(),
        }
    }

    /// What `then` makes of the crate's captures, read again from the glob
    /// and the path with each answer the predicate gave in turn, so that
    /// they are what was taken.
    ///
    /// # Errors
    ///
    /// What `then` fails with, and an `Error` where the captures were made
    /// by no glob, which only reflection reaches: it is made before it is
    /// known to be needed, as a closure for it would be code no call runs.
    pub(super) fn again<T>(
        &self,
        then: impl FnOnce(&lunarlight_glob::Captures<'_>) -> Result<T, PhpException>,
    ) -> Result<T, PhpException> {
        let unmade = failure::failed("the captures are of no glob", "only a glob makes them");
        let mut answers = self.answers.iter().copied();
        let found = self
            .glob
            .as_ref()
            .and_then(|glob| glob.captures_with(&self.path, |_| answers.next().unwrap_or(true)));
        found.as_ref().ok_or(unmade).and_then(then)
    }
}

/// What a named slot would take of a path, which a predicate is asked of:
/// the slot's name, the text, where in the path it is, and what of the
/// path follows it, so that the predicate may hold a slot to what stands
/// after it as well as to what it takes. Only the extension makes one.
#[php_class]
#[php(name = "Lunarlight\\Glob\\Candidate")]
#[php(flags = ClassFlags::Final.union(ClassFlags::NotSerializable).union(ClassFlags::NoDynamicProperties))]
#[php(no_constructor, modifier = made_by_factories)]
#[derive(Clone, Default)]
pub struct Candidate {
    name: String,
    // The path the slot is in, shared by every candidate of one walk: a
    // predicate is asked of as many texts as the path has bytes, times a
    // slot's bound, so each holds where its text is rather than a copy of
    // it and of the rest of the path.
    path: Arc<str>,
    start: usize,
    end: usize,
}

#[php_impl]
impl Candidate {
    /// The name of the slot.
    #[php(getter)]
    pub fn get_name(&self) -> String {
        self.name.clone()
    }

    /// What the slot would take, which may be nothing.
    #[php(getter)]
    pub fn get_text(&self) -> String {
        self.path
            .get(self.start..self.end)
            .unwrap_or_default()
            .to_owned()
    }

    /// Where in the path what the slot would take starts, in bytes.
    #[php(getter)]
    pub fn get_start(&self) -> i64 {
        whole(self.start)
    }

    /// Where in the path what the slot would take ends, in bytes.
    #[php(getter)]
    pub fn get_end(&self) -> i64 {
        whole(self.end)
    }

    /// The rest of the path after it, which the rest of the glob is to
    /// take: empty where the slot would take the path to its end.
    #[php(getter)]
    pub fn get_after(&self) -> String {
        self.path.get(self.end..).unwrap_or_default().to_owned()
    }
}

impl Candidate {
    /// The crate's candidate, a slot of `path`.
    pub(super) fn of(path: &Arc<str>, candidate: lunarlight_glob::Candidate<'_>) -> Self {
        let range = candidate.range();
        Self {
            name: candidate.name().to_owned(),
            path: Arc::clone(path),
            start: range.start,
            end: range.end,
        }
    }
}
