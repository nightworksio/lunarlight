//! A translation's placeholders, held to its source's.

use std::collections::BTreeMap;

use super::{Placeholder, PlaceholderKind};
use crate::Span;

/// Something about a translation's placeholders that its source's do not
/// say.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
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

/// The placeholders of a message, by what they refer to, each with the
/// first of them and how many take it as each conversion.
#[derive(Default)]
struct Uses<'p> {
    order: Vec<PlaceholderKind>,
    by: BTreeMap<PlaceholderKind, (&'p Placeholder, BTreeMap<Option<&'p str>, usize>)>,
}

impl<'p> Uses<'p> {
    fn of(placeholders: &'p [Placeholder]) -> Self {
        let mut uses = Self::default();
        for placeholder in placeholders {
            let refers = refers(placeholder);
            let (_, conversions) = uses.by.entry(refers.clone()).or_insert_with(|| {
                uses.order.push(refers);
                (placeholder, BTreeMap::new())
            });
            let count = conversions
                .entry(placeholder.conversion.as_deref())
                .or_default();
            *count = count.saturating_add(1);
        }
        uses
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
    for refers in &asked.order {
        if let (None, Some((first, _))) = (given.by.get(refers), asked.by.get(refers)) {
            found.push(Mismatch {
                kind: MismatchKind::Missing,
                placeholder: refers.clone(),
                span: first.span.clone(),
            });
        }
    }
    for refers in &given.order {
        let Some((first, has)) = given.by.get(refers) else {
            continue;
        };
        let kind = match asked.by.get(refers) {
            None => MismatchKind::Unknown,
            Some((_, needs)) if !needs.keys().eq(has.keys()) => MismatchKind::OtherConversion,
            Some((_, needs)) if needs != has => MismatchKind::OtherCount,
            Some(_) => continue,
        };
        found.push(Mismatch {
            kind,
            placeholder: refers.clone(),
            span: first.span.clone(),
        });
    }
    found
}
