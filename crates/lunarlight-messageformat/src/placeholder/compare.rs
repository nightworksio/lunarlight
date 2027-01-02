//! A translation's placeholders, held to its source's.

use std::collections::BTreeMap;

use super::{Placeholder, PlaceholderKind};
use crate::Span;

/// Something about a translation's placeholders that its source's do not
/// say.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Mismatch {
    /// What it is.
    pub kind: MismatchKind,
    /// What the placeholders it is about refer to. One taken in order is
    /// named by the place that makes it, as
    /// [`Positional`](PlaceholderKind::Positional), because that is the
    /// argument it takes whichever way it is written.
    pub placeholder: PlaceholderKind,
    /// Where the first of them is: in the source for one that is missing,
    /// and in the translation otherwise.
    pub span: Span,
}

/// What is wrong with a translation's placeholders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum MismatchKind {
    /// The source refers to this, and the translation does not.
    Missing,
    /// The translation refers to this, and the source does not.
    Unknown,
    /// Both refer to it, and the translation takes it as something else,
    /// as `%d` for `%s`.
    OtherConversion,
    /// Both take it alike, and the translation has another number of
    /// placeholders for it. A language may say a name twice, or once where
    /// the source says it twice, so this is for a caller that holds the
    /// placeholders as a multiset, and one that holds them as a set passes
    /// over it.
    OtherCount,
}

impl MismatchKind {
    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Missing => "missing",
            Self::Unknown => "unknown",
            Self::OtherConversion => "other_conversion",
            Self::OtherCount => "other_count",
        }
    }
}

/// What a placeholder refers to, with one taken in order named by its
/// place.
fn refers(placeholder: &Placeholder) -> PlaceholderKind {
    match &placeholder.kind {
        PlaceholderKind::Next(place) => PlaceholderKind::Positional(*place),
        other => other.clone(),
    }
}

/// The placeholders of a message, by what they refer to.
#[derive(Default)]
struct Uses<'p> {
    by: BTreeMap<PlaceholderKind, Use<'p>>,
}

/// The placeholders of a message that refer to one argument.
struct Use<'p> {
    /// Where the first of them is among the message's arguments.
    order: usize,
    /// The first of them.
    first: &'p Placeholder,
    /// How many take it as each conversion.
    conversions: BTreeMap<Option<&'p str>, usize>,
}

impl<'p> Uses<'p> {
    fn of(placeholders: &'p [Placeholder]) -> Self {
        let mut by = BTreeMap::new();
        for placeholder in placeholders {
            let order = by.len();
            let taken = by.entry(refers(placeholder)).or_insert_with(|| Use {
                order,
                first: placeholder,
                conversions: BTreeMap::new(),
            });
            let count = taken
                .conversions
                .entry(placeholder.conversion.as_deref())
                .or_default();
            *count = count.saturating_add(1);
        }
        Self { by }
    }

    /// What the message refers to, in the order of the first placeholder
    /// of each.
    fn ordered(&self) -> Vec<(&PlaceholderKind, &Use<'p>)> {
        let mut ordered: Vec<_> = self.by.iter().collect();
        ordered.sort_by_key(|(_, taken)| taken.order);
        ordered
    }
}

/// What is wrong with `translation`'s placeholders as those of a
/// translation of `source`, both read in one syntax: what each refers to,
/// what it is taken as, and how often.
///
/// A translation may say its arguments in another order, so they are
/// compared by what they refer to and not by where they are: `%s %d` and
/// `%2$d %1$s` take the same arguments alike. The source's missing come
/// first, in its order, and then the rest, in the translation's.
///
/// A placeholder is taken to end where its syntax says. Laravel's does not,
/// since it has no end but that of its key, so [`Style::compare`] holds its
/// messages by [`compare_laravel`].
///
/// [`Style::compare`]: super::Style::compare
/// [`compare_laravel`]: super::compare_laravel
///
/// ```
/// use lunarlight_messageformat::placeholder::{self, MismatchKind};
///
/// let source = placeholder::printf("%s has %d files")?;
/// let translation = placeholder::printf("%2$d bestanden van %1$s")?;
/// assert!(placeholder::compare(&source, &translation).is_empty());
///
/// let wrong = placeholder::printf("%s heeft %s bestanden")?;
/// let found = placeholder::compare(&source, &wrong);
/// assert_eq!(found[0].kind, MismatchKind::OtherConversion);
/// assert_eq!(found[0].span, 9..11);
/// # Ok::<(), placeholder::PlaceholderError>(())
/// ```
#[must_use]
pub fn compare(source: &[Placeholder], translation: &[Placeholder]) -> Vec<Mismatch> {
    let asked = Uses::of(source);
    let given = Uses::of(translation);
    let mut found = Vec::new();
    for (refers, needs) in asked.ordered() {
        if !given.by.contains_key(refers) {
            found.push(Mismatch {
                kind: MismatchKind::Missing,
                placeholder: refers.clone(),
                span: needs.first.span.clone(),
            });
        }
    }
    for (refers, has) in given.ordered() {
        let kind = match asked.by.get(refers) {
            None => MismatchKind::Unknown,
            Some(needs) if !needs.conversions.keys().eq(has.conversions.keys()) => {
                MismatchKind::OtherConversion
            }
            Some(needs) if needs.conversions != has.conversions => MismatchKind::OtherCount,
            Some(_) => continue,
        };
        found.push(Mismatch {
            kind,
            placeholder: refers.clone(),
            span: has.first.span.clone(),
        });
    }
    found
}
