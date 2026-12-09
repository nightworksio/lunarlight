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
        Self::of("cardinal", locale)
    }

    /// The rules for which one it is: the 1st, the 2nd.
    #[must_use]
    pub fn ordinal(locale: &Tag) -> Self {
        Self::of("ordinal", locale)
    }

    /// The rules of `locale`, or of `und`, which a language CLDR has no
    /// rules for has: `other` alone.
    fn of(kind: &str, locale: &Tag) -> Self {
        let rules = locales::find(kind, locale).or_else(|| locales::undetermined(kind));
        Self(rules.unwrap_or("other 0/"))
    }

    /// The form that goes with `number`. How it is written matters: some
    /// languages have another one for 1.0 than for 1.
    #[must_use]
    pub fn category(self, number: &Number) -> Category {
        let operands = Operands::of(number);
        self.rules()
            .find_map(|(category, _, rule)| operands.fit(rule).then_some(category))
            .unwrap_or(Category::Other)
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

/// The digits as a number. Of one that is too long it is the end, with a 1
/// before it: the rules ask for its last digits, and whether it is a small
/// one.
fn digits(text: &str) -> u64 {
    const LONG: u64 = 1_000_000_000;
    text.bytes().fold(0, |number, digit| {
        let number = number
            .saturating_mul(10)
            .saturating_add(u64::from(digit.saturating_sub(b'0')));
        if number < LONG {
            number
        } else {
            (number % LONG).saturating_add(LONG)
        }
    })
}

#[cfg(test)]
mod tests;
