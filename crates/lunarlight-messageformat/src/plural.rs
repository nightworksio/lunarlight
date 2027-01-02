//! Which form of a word goes with a number.
//!
//! The rules are CLDR's, for every language that has any.

use std::fmt;

use lunarlight_locale::Tag;

use crate::{Number, locales};

/// A form of a word. What it is for differs in every language: `Two` is for
/// 22 as well in some, and `One` for 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    /// `zero`
    Zero,
    /// `one`
    One,
    /// `two`
    Two,
    /// `few`
    Few,
    /// `many`
    Many,
    /// `other`, which every language has.
    Other,
}

// `Category::named`, the value whose name is the one asked for.
lunarlight_named::named!(Category);

impl Category {
    /// Every category there is.
    pub const ALL: [Self; 6] = [
        Self::Zero,
        Self::One,
        Self::Two,
        Self::Few,
        Self::Many,
        Self::Other,
    ];

    /// Its name, as it is written in a message.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::One => "one",
            Self::Two => "two",
            Self::Few => "few",
            Self::Many => "many",
            Self::Other => "other",
        }
    }

    /// The name of each of `categories`, in their order.
    #[must_use]
    pub fn names(categories: &[Self]) -> Vec<&'static str> {
        categories.iter().map(|category| category.name()).collect()
    }
}

/// The rules of a language for which form goes with a number.
///
/// ```
/// use lunarlight_messageformat::{Category, PluralRules};
///
/// let polish = PluralRules::cardinal(&"pl".parse()?);
/// assert_eq!(polish.category(&22.into()), Category::Few);
/// # Ok::<(), lunarlight_locale::TagError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PluralRules(&'static str);

impl PluralRules {
    /// The rules for how many there are: 1 file, 2 files.
    #[must_use]
    pub fn cardinal(locale: &Tag) -> Self {
        Self::of("cardinal", Some(locale))
    }

    /// The rules for which one it is: the 1st, the 2nd.
    #[must_use]
    pub fn ordinal(locale: &Tag) -> Self {
        Self::of("ordinal", Some(locale))
    }

    /// The rules for how many there are in the locale `text` names, and
    /// those of `und` where it is no tag.
    pub(crate) fn counting(text: &str) -> Self {
        let locale: Option<Tag> = text.parse().ok();
        Self::of("cardinal", locale.as_ref())
    }

    /// The rules of `locale`, or of `und`, which a language CLDR has no
    /// rules for has, as what is no locale does: `other` alone.
    fn of(kind: &str, locale: Option<&Tag>) -> Self {
        let rules = locale
            .and_then(|locale| locales::find(kind, locale))
            .or_else(|| locales::undetermined(kind));
        Self(rules.unwrap_or("other 0/"))
    }

    /// The form that goes with `number`. How it is written matters: some
    /// languages have another one for 1.0 than for 1.
    #[must_use]
    pub fn category(self, number: &Number) -> Category {
        self.fitting(&Operands::of(number))
    }

    /// The form that goes with a whole number: what
    /// [`category`](Self::category) gives for it, without writing it.
    pub(crate) fn whole(self, number: u64) -> Category {
        self.fitting(&Operands {
            i: long(number),
            v: 0,
            f: 0,
            t: 0,
        })
    }

    /// The first form whose rule the operands fit, or `Other`.
    fn fitting(self, operands: &Operands) -> Category {
        self.rules()
            .find_map(|(category, _, rule)| operands.fit(rule).then_some(category))
            .unwrap_or(Category::Other)
    }

    /// What the rules ask of a whole number: each range of numbers that
    /// it, or its remainder, is held to, as the modulus, the first and the
    /// last, with a modulus of 0 where the number itself is asked. Whatever
    /// else a rule asks is of a fraction's digits or of an exponent, which a
    /// whole number has none of.
    pub(crate) fn asked(self) -> impl Iterator<Item = (u64, u64, u64)> {
        self.rules()
            .flat_map(|(_, _, rule)| rule.split(['|', '&']))
            .filter_map(|comparison| comparison.split_once('='))
            .filter_map(|(left, right)| {
                let left = left.strip_suffix('!').unwrap_or(left);
                let (operand, modulus) = left.split_once('%').unwrap_or((left, "0"));
                let modulus: u64 = modulus.parse().ok()?;
                matches!(operand, "n" | "i").then_some((modulus, right))
            })
            .flat_map(|(modulus, ranges)| {
                ranges.split(',').filter_map(move |range| {
                    let (first, last) = range.split_once("..").unwrap_or((range, range));
                    Some((modulus, first.parse().ok()?, last.parse().ok()?))
                })
            })
    }

    /// The forms the language has, each with the first number it is for. One
    /// that is for fractions alone has a fraction there.
    pub fn categories(self) -> impl Iterator<Item = (Category, &'static str)> {
        self.rules().map(|(category, samples, _)| {
            let (integers, decimals) = samples.split_once('/').unwrap_or((samples, ""));
            let first = if integers.is_empty() {
                decimals
            } else {
                integers
            };
            (
                category,
                first.split([',', '~', '…']).next().unwrap_or(first),
            )
        })
    }

    /// The forms the language has, each with CLDR's samples of the numbers
    /// it is for, so that an editor can show them beside the field of
    /// each: `one` in Russian is for 1, 21, 31 and more, and `few` for 2 to
    /// 4, 22 to 24 and more.
    ///
    /// The samples are CLDR's `@integer` and `@decimal` entries, at most 8
    /// of each, in CLDR's order. One that CLDR writes with an exponent, as
    /// `1c6`, is left out, since a number of a message has none.
    ///
    /// ```
    /// use lunarlight_messageformat::{Category, PluralRules};
    ///
    /// let russian = PluralRules::cardinal(&"ru".parse()?);
    /// let (category, few) = russian.samples().nth(1).unwrap();
    /// assert_eq!(category, Category::Few);
    /// assert_eq!((few.integers[0].first, few.integers[0].last), ("2", "4"));
    /// assert!(few.more_integers);
    /// # Ok::<(), lunarlight_locale::TagError>(())
    /// ```
    pub fn samples(self) -> impl Iterator<Item = (Category, Samples)> {
        self.rules().map(|(category, samples, _)| {
            let (integers, decimals) = samples.split_once('/').unwrap_or((samples, ""));
            let (integers, more_integers) = listed(integers);
            let (decimals, more_decimals) = listed(decimals);
            let samples = Samples {
                integers,
                more_integers,
                decimals,
                more_decimals,
            };
            (category, samples)
        })
    }

    /// The categories, their samples and their rules. `Other` has no rule.
    fn rules(self) -> impl Iterator<Item = (Category, &'static str, &'static str)> {
        self.0.split(';').filter_map(|rule| {
            let (name, rest) = rule.split_once(' ')?;
            let (samples, rule) = rest.split_once(' ').unwrap_or((rest, ""));
            Some((Category::named(name)?, samples, rule))
        })
    }
}

/// CLDR's samples of the numbers a plural category is for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Samples {
    /// Whole numbers, at most 8.
    pub integers: Vec<Sample>,
    /// Whether CLDR has more whole numbers than these.
    pub more_integers: bool,
    /// Numbers with a fraction, at most 8. A language whose category is for
    /// whole numbers alone has none, and every ordinal is.
    pub decimals: Vec<Sample>,
    /// Whether CLDR has more numbers with a fraction than these.
    pub more_decimals: bool,
}

/// A number, or a range of them, as CLDR writes a sample: `2~4` is 2, 3 and
/// 4, and `0.0~1.5` every number with one digit after the point between.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Sample {
    /// The first number, as CLDR writes it: `1.0` is not `1`.
    pub first: &'static str,
    /// The last number, which is the first for a sample that is no range.
    pub last: &'static str,
}

/// As CLDR writes it: the number, or `first~last` for a range.
impl fmt::Display for Sample {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.first == self.last {
            formatter.write_str(self.first)
        } else {
            write!(formatter, "{}~{}", self.first, self.last)
        }
    }
}

/// The samples a field writes, with commas between them, and whether `…`
/// after them says that CLDR's list goes on.
fn listed(field: &'static str) -> (Vec<Sample>, bool) {
    let (entries, more) = field
        .strip_suffix('…')
        .map_or((field, false), |entries| (entries, true));
    let samples = entries
        .split(',')
        .filter(|entry| !entry.is_empty())
        .map(|entry| {
            let (first, last) = entry.split_once('~').unwrap_or((entry, entry));
            Sample { first, last }
        })
        .collect();
    (samples, more)
}

/// What the rules ask of a number. Their names are CLDR's.
struct Operands {
    /// The digits before the decimal point.
    i: u64,
    /// How many digits there are after it.
    v: u64,
    /// The digits after it.
    f: u64,
    /// The same, without the zeros at the end.
    t: u64,
}

impl Operands {
    fn of(number: &Number) -> Self {
        let written = number.to_string();
        let written = written.trim_start_matches('-');
        let (whole, fraction) = written.split_once('.').unwrap_or((written, ""));
        Self {
            i: digits(whole),
            v: fraction.bytes().map(|_| 1).sum(),
            f: digits(fraction),
            t: digits(fraction.trim_end_matches('0')),
        }
    }

    /// Whether the number fits a rule: one of the alternatives between `|`, of
    /// which all that is between `&` must be so.
    fn fit(&self, rule: &str) -> bool {
        rule.split('|')
            .any(|all| all.split('&').all(|one| self.holds(one) == Some(true)))
    }

    /// Whether a comparison such as `n%10=2..4,9` is so.
    fn holds(&self, comparison: &str) -> Option<bool> {
        let (left, right) = comparison.split_once('=')?;
        let (operand, differs) = left
            .strip_suffix('!')
            .map_or((left, false), |left| (left, true));
        let (operand, modulus) = operand.split_once('%').unwrap_or((operand, "0"));
        let value = match operand {
            "n" | "i" => self.i,
            "v" => self.v,
            "f" => self.f,
            "t" => self.t,
            // How many zeros a short form such as "2M" leaves out: none.
            _ => 0,
        };
        let value = value.checked_rem(modulus.parse().ok()?).unwrap_or(value);
        let among = right.split(',').any(|range| {
            let (first, last) = range.split_once("..").unwrap_or((range, range));
            first.parse().is_ok_and(|first: u64| first <= value)
                && last.parse().is_ok_and(|last: u64| value <= last)
        });
        // A fraction is none of the whole numbers.
        let whole = operand != "n" || self.t == 0;
        Some((among && whole) != differs)
    }
}

/// The first number that is too long to be held whole: the rules ask for
/// the last digits of a number, none for more than nine, and whether it is
/// a small one.
const LONG: u64 = 1_000_000_000;

/// A number as the rules are asked of it: itself, or of one that is too
/// long its end, with a 1 before it.
fn long(number: u64) -> u64 {
    number
        .checked_sub(LONG)
        .map_or(number, |over| (over % LONG).saturating_add(LONG))
}

/// The digits as a number. Of one that is too long it is the end, with a 1
/// before it: the rules ask for its last digits, and whether it is a small
/// one.
fn digits(text: &str) -> u64 {
    text.bytes().fold(0, |number, digit| {
        long(
            number
                .saturating_mul(10)
                .saturating_add(u64::from(digit.saturating_sub(b'0'))),
        )
    })
}

#[cfg(test)]
mod tests;
