//! What the conditions of a plain message cover of the forms a locale has.

use std::collections::{BTreeMap, BTreeSet};

use super::{Choice, Condition, locales, plural_forms};
use crate::gettext::common;
use crate::{Category, PluralForms, PluralRules};

/// What a plain message covers of the forms a locale has, as
/// [`Choice::coverage`] finds it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Coverage {
    categories: Vec<(Category, Extent)>,
    findings: Vec<ChoiceFinding>,
}

impl Coverage {
    /// Each of CLDR's categories that a whole count of the locale has, in
    /// CLDR's order, with how far the message covers it.
    #[must_use]
    pub fn categories(&self) -> &[(Category, Extent)] {
        &self.categories
    }

    /// What is wrong with the message in the locale: first the conditions
    /// that hold no count, then the categories that are not covered fully,
    /// the forms without a segment, and the segments no count takes.
    #[must_use]
    pub fn findings(&self) -> &[ChoiceFinding] {
        &self.findings
    }
}

/// How far a message covers a category: how many of its counts take a
/// segment that is theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Extent {
    /// Every count of the category.
    Fully,
    /// Some counts, and not others.
    Partly,
    /// No count.
    NotAtAll,
}

impl Extent {
    /// The name it has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Fully => "fully",
            Self::Partly => "partly",
            Self::NotAtAll => "not_at_all",
        }
    }
}

/// Something wrong with a plain message in a locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ChoiceFinding {
    /// The message has more segments than are checked, and nothing else is
    /// said of it.
    TooManySegments {
        /// How many it has.
        segments: usize,
    },
    /// The conditions of the message and the rules of the locale ask for
    /// more counts than are tried, and nothing else is said of it.
    TooManyCounts {
        /// How many they ask for.
        counts: u64,
    },
    /// The condition of this segment holds no count: it is
    /// [`Condition::NoCount`] or [`Condition::Unread`].
    EmptyCondition {
        /// The segment.
        segment: usize,
    },
    /// Some counts of this category take a segment that is theirs, and
    /// this count, the first that does not, takes this segment.
    PartlyCovered {
        /// The category.
        category: Category,
        /// The count.
        count: u64,
        /// The segment it takes.
        segment: usize,
    },
    /// No count of this category takes a segment that is its own, and this
    /// count, the first of them, takes this segment.
    NotCovered {
        /// The category.
        category: Category,
        /// The count.
        count: u64,
        /// The segment it takes.
        segment: usize,
    },
    /// No condition holds this count, the first such, and the message has
    /// no segment at the index of its form, so Laravel takes the first
    /// segment.
    MissingForm {
        /// The form, which is the index.
        form: usize,
        /// The count.
        count: u64,
    },
    /// No count takes this segment.
    UnusedSegment {
        /// The segment.
        segment: usize,
    },
}

impl ChoiceFinding {
    /// The name its kind has in every language, in `snake_case`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::TooManySegments { .. } => "too_many_segments",
            Self::TooManyCounts { .. } => "too_many_counts",
            Self::EmptyCondition { .. } => "empty_condition",
            Self::PartlyCovered { .. } => "partly_covered",
            Self::NotCovered { .. } => "not_covered",
            Self::MissingForm { .. } => "missing_form",
            Self::UnusedSegment { .. } => "unused_segment",
        }
    }
}

/// The counts that show everything a message does in a locale.
///
/// The segment and the category of a count go on for ever in a pattern, so
/// a few counts stand for all of them. What says so is read from the rules
/// themselves, and three things are true of a count that is not below
/// `from`:
///
/// - every rule that holds the count itself to a number has passed its
///   number, and Laravel's rule goes on by its period;
/// - what the rules ask of a remainder is the same a `period` on, which
///   every modulus divides;
/// - between two counts at which a remainder by a long modulus enters or
///   leaves a range a rule names, the `turns`, it is the same a `short`
///   period on.
///
/// So between two bounds of the message's conditions, the counts of the
/// first `period` say everything, and of those the first `short` after
/// each turn do. Each such count is the first of all the counts like it.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Pattern {
    /// The count from which the pattern holds.
    pub(super) from: u64,
    /// The period of everything.
    pub(super) period: u64,
    /// The period of what has a short one.
    pub(super) short: u64,
    /// Each long modulus, with a remainder at which what a rule asks of it
    /// changes.
    pub(super) turns: Vec<(u64, u64)>,
}

impl Pattern {
    /// The longest period that counts are walked through one by one.
    pub(super) const MOST_WALKED: u64 = 1000;

    /// The pattern of Laravel's `forms` and CLDR's `rules` together.
    pub(super) fn of(forms: &PluralForms, rules: PluralRules) -> Self {
        // Every rule of Laravel's goes on in a pattern.
        let (period, from) = forms.turns().unwrap_or((1, 0));
        let mut pattern = Self {
            from,
            period,
            short: period,
            turns: Vec::new(),
        };
        for (modulus, first, last) in rules.asked() {
            let after = last.saturating_add(1);
            if modulus == 0 {
                pattern.from = pattern.from.max(after);
                continue;
            }
            pattern.period = common(pattern.period, modulus);
            let short = common(pattern.short, modulus);
            if short <= Self::MOST_WALKED {
                pattern.short = short;
            } else {
                for turn in [first, after] {
                    pattern
                        .turns
                        .push((modulus, turn.checked_rem(modulus).unwrap_or(0)));
                }
            }
        }
        pattern.turns.sort_unstable();
        pattern.turns.dedup();
        pattern
    }

    /// Shows `see` each count that stands for others, in rising order: all
    /// below `from`, and those of each stretch between two of `bounds`,
    /// the counts at which a condition of the message begins or has ended.
    pub(super) fn counts(&self, bounds: &[u64], mut see: impl FnMut(u64)) {
        self.runs(bounds, |first, last| (first..=last).for_each(&mut see));
    }

    /// How many counts [`counts`](Self::counts) shows for these bounds,
    /// where they are more than `most`. Nothing is asked of a count to
    /// tell.
    pub(super) fn past(&self, bounds: &[u64], most: u64) -> Option<u64> {
        let mut shown = 0_u64;
        self.runs(bounds, |first, last| {
            let run = last.saturating_sub(first).saturating_add(1);
            shown = shown.saturating_add(run);
        });
        Some(shown).filter(|shown| *shown > most)
    }

    /// Shows `see` the first and the last of each run of counts that stand
    /// for others, in rising order.
    fn runs(&self, bounds: &[u64], mut see: impl FnMut(u64, u64)) {
        if let Some(last) = self.from.checked_sub(1) {
            see(0, last);
        }
        let mut starts: Vec<u64> = bounds.iter().map(|bound| self.from.max(*bound)).collect();
        starts.push(self.from);
        starts.sort_unstable();
        starts.dedup();
        let ends = starts.iter().skip(1).map(|next| next.saturating_sub(1));
        for (first, last) in starts.iter().zip(ends.chain([u64::MAX])) {
            self.stretch(*first, last, &mut see);
        }
    }

    /// Shows `see` the runs of counts that stand for all from `first` to
    /// `last`, between which no condition begins or ends.
    fn stretch(&self, first: u64, last: u64, see: &mut impl FnMut(u64, u64)) {
        let last = last.min(first.saturating_add(self.period));
        let mut marks = vec![first];
        for (modulus, turn) in &self.turns {
            // The last count that is not past `first` and has no remainder,
            // and from it each count with this one. One that is not past
            // `first` is `first`, which is a mark.
            let under = first.checked_rem(*modulus).unwrap_or(0);
            let mut mark = first.saturating_sub(under).checked_add(*turn);
            while let Some(count) = mark.filter(|count| *count <= last) {
                marks.push(count.max(first));
                mark = count.checked_add(*modulus);
            }
        }
        marks.sort_unstable();
        marks.dedup();
        let ends = marks.iter().skip(1).map(|next| next.saturating_sub(1));
        for (mark, end) in marks.iter().zip(ends.chain([last])) {
            let end = end.min(mark.saturating_add(self.short.saturating_sub(1)));
            see(*mark, end);
        }
    }
}

/// What the counts of one category do.
#[derive(Clone, Copy, Default)]
struct Seen {
    /// Whether one takes a segment that is its own.
    right: bool,
    /// The first that does not, and the segment it takes.
    stray: Option<(u64, usize)>,
}

impl Choice {
    /// The most segments [`coverage`](Self::coverage) checks. Laravel's
    /// longest rule has 6 forms.
    pub const MOST_COVERED: usize = 16;

    /// The most counts [`coverage`](Self::coverage) tries. Only Cornish,
    /// whose rules are CLDR's longest, asks for more, of a message with
    /// ten ranges or more that are wide and apart from each other. Every
    /// other locale asks for under 4000 of the longest message checked.
    pub const MOST_COUNTS: u64 = 1_000_000;

    /// What the message covers of the forms `locale` has, for whole
    /// counts: for each of CLDR's categories whether every count of it,
    /// some or none takes a segment that is its own, and the first count
    /// that does not.
    ///
    /// The locale is the text Laravel is given, such as `pt_BR`. Laravel's
    /// own rule for it, which [`plural_forms`] gives, says which segment a
    /// count takes, and CLDR's rules for it, read as the tag it is with
    /// `-` for `_`, say what the categories are.
    ///
    /// A segment with a condition is for the counts that are like one the
    /// condition names, its first or its last: those of its category, and
    /// those the rule Laravel has for the locale puts in one form with it.
    /// So `[2,4]` is for `few` in Polish, and 22, which it does not hold,
    /// strays where it takes a segment for `many`. A million in French,
    /// which CLDR alone tells from 2, does not.
    ///
    /// A count that takes a segment without a condition by its index is
    /// where Laravel puts it. That is its own unless a segment with a
    /// condition is before it: Laravel counts that one too, so the index
    /// is a segment too far. A count whose form has no segment takes the
    /// first, which is not its own. A message of one segment is all there
    /// is to take.
    ///
    /// Every count is accounted for, and none is tried that another stands
    /// for, so a range costs the same however wide it is. How many are
    /// tried is said by the rules of the locale and by how many conditions
    /// the message has: a few hundred for each condition, and some 52 000
    /// in Cornish, whose rules are CLDR's longest. A message that asks for
    /// more than [`MOST_COUNTS`](Self::MOST_COUNTS) is not tried, and has
    /// that for its one finding.
    ///
    /// ```
    /// use lunarlight_messageformat::Category;
    /// use lunarlight_messageformat::laravel::{Choice, ChoiceFinding, Extent};
    ///
    /// let coverage = Choice::parse("{1} dzień|[2,4] dni|[5,*] dni").coverage("pl");
    /// assert_eq!(
    ///     coverage.categories(),
    ///     [
    ///         (Category::One, Extent::Fully),
    ///         (Category::Few, Extent::Partly),
    ///         (Category::Many, Extent::Fully),
    ///     ]
    /// );
    /// let stray = ChoiceFinding::PartlyCovered { category: Category::Few, count: 22, segment: 2 };
    /// assert_eq!(coverage.findings(), [stray]);
    /// ```
    #[must_use]
    pub fn coverage(&self, locale: &str) -> Coverage {
        let segments = self.segments();
        if segments.len() > Self::MOST_COVERED {
            let findings = vec![ChoiceFinding::TooManySegments {
                segments: segments.len(),
            }];
            return Coverage {
                categories: Vec::new(),
                findings,
            };
        }
        let told = Told::of(locale);
        let alone = segments.len() == 1;
        // What each condition names: its first count, and its last where
        // it has one, since `*` is the largest there is.
        let mut conditions = Vec::new();
        let mut bounds = Vec::new();
        for segment in segments {
            let mut names = Vec::new();
            if let Condition::Counts { first, last } = segment.condition {
                names.push(told.kind(first));
                if last < u64::MAX {
                    names.push(told.kind(last));
                }
                bounds.push(first);
                bounds.extend(last.checked_add(1));
            }
            conditions.push(names);
        }
        let mut seen: BTreeMap<Category, Seen> = BTreeMap::new();
        let mut used = BTreeSet::new();
        let mut missing = BTreeMap::new();
        let pattern = Pattern::of(&told.forms, told.rules);
        if let Some(counts) = pattern.past(&bounds, Self::MOST_COUNTS) {
            let findings = vec![ChoiceFinding::TooManyCounts { counts }];
            return Coverage {
                categories: Vec::new(),
                findings,
            };
        }
        pattern.counts(&bounds, |count| {
            let kind = told.kind(count);
            let place = self.place(count, &told.forms);
            let own = place.is_some_and(|at| match conditions.get(at) {
                Some(names) if !names.is_empty() => {
                    names.iter().any(|name| told.alike(*name, kind))
                }
                // Laravel's index counts a segment with a condition too,
                // so one after it is a segment too far.
                _ => conditions.iter().take(at).all(Vec::is_empty),
            });
            if place.is_none() && !alone {
                missing.entry(kind.form).or_insert(count);
            }
            let taken = place.unwrap_or(0);
            used.insert(taken);
            let tally = seen.entry(kind.category).or_default();
            if own || alone {
                tally.right = true;
            } else {
                tally.stray.get_or_insert((count, taken));
            }
        });
        let mut coverage = Coverage::default();
        for (segment, read) in segments.iter().enumerate() {
            if matches!(read.condition, Condition::NoCount | Condition::Unread) {
                let empty = ChoiceFinding::EmptyCondition { segment };
                coverage.findings.push(empty);
            }
        }
        for (category, seen) in seen {
            coverage.note(category, seen);
        }
        let missing = missing
            .into_iter()
            .map(|(form, count)| ChoiceFinding::MissingForm { form, count });
        let unused = (0..segments.len())
            .filter(|segment| !used.contains(segment))
            .map(|segment| ChoiceFinding::UnusedSegment { segment });
        coverage.findings.extend(missing.chain(unused));
        coverage
    }
}

/// A count as a locale tells it from others.
#[derive(Clone, Copy)]
struct Kind {
    /// Its category, by CLDR's rules.
    category: Category,
    /// Its form, by Laravel's rule.
    form: usize,
}

/// What tells the counts of a locale apart.
struct Told {
    /// Laravel's rule.
    forms: PluralForms,
    /// CLDR's rules.
    rules: PluralRules,
    /// Whether Laravel has a rule for the locale, and not only the one
    /// form it has for every locale it does not name.
    named: bool,
}

impl Told {
    /// What tells the counts of `locale` apart, as Laravel writes it.
    fn of(locale: &str) -> Self {
        Self {
            forms: plural_forms(locale),
            rules: PluralRules::counting(&locale.replace('_', "-")),
            named: locales().any(|named| named == locale),
        }
    }

    /// What `count` is in the locale.
    fn kind(&self, count: u64) -> Kind {
        Kind {
            category: self.rules.whole(count),
            form: self.forms.form(count),
        }
    }

    /// Whether two counts are alike: of one category, or in one form of
    /// the rule Laravel has for the locale.
    fn alike(&self, one: Kind, other: Kind) -> bool {
        one.category == other.category || (self.named && one.form == other.form)
    }
}

impl Coverage {
    /// Notes how far a category is covered, by what its counts were seen
    /// to do.
    fn note(&mut self, category: Category, seen: Seen) {
        let extent = match seen.stray {
            None => Extent::Fully,
            Some((count, segment)) if seen.right => {
                self.findings.push(ChoiceFinding::PartlyCovered {
                    category,
                    count,
                    segment,
                });
                Extent::Partly
            }
            Some((count, segment)) => {
                self.findings.push(ChoiceFinding::NotCovered {
                    category,
                    count,
                    segment,
                });
                Extent::NotAtAll
            }
        };
        self.categories.push((category, extent));
    }
}

#[cfg(test)]
mod tests;
