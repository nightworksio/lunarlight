//! Which form of a word goes with a number.
//!
//! The rules are CLDR's, for every language that has any. `data/README.md`
//! says what the lines hold and how to take a newer release.

use lunarlight_locale::Tag;

use crate::Number;

const LOCALES: &str = include_str!("../data/locales.txt");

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

    /// The category with this name.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|category| category.name() == name)
    }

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

    fn of(kind: &str, locale: &Tag) -> Self {
        let rules = candidates(locale)
            .iter()
            .find_map(|tag| lines(kind).find(|(tags, _)| has(tags, tag)));
        Self(rules.map_or("other 0", |(_, rules)| rules))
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
        self.rules().map(|(category, number, _)| (category, number))
    }

    /// The categories, their numbers and their rules. `Other` has no rule.
    fn rules(self) -> impl Iterator<Item = (Category, &'static str, &'static str)> {
        self.0.split(';').filter_map(|rule| {
            let (name, rest) = rule.split_once(' ')?;
            let (number, rule) = rest.split_once(' ').unwrap_or((rest, ""));
            Some((Category::named(name)?, number, rule))
        })
    }
}

/// The first field after `kind` on each of its lines, and the rest of the line.
fn lines(kind: &str) -> impl Iterator<Item = (&'static str, &'static str)> {
    LOCALES
        .lines()
        .filter_map(move |line| line.strip_prefix(kind)?.strip_prefix(';'))
        .map(|line| line.split_once(';').unwrap_or((line, "")))
}

fn has(words: &str, word: &str) -> bool {
    words.split(' ').any(|known| known == word)
}

/// What to look for a locale as: with its region, and without.
fn candidates(locale: &Tag) -> [String; 2] {
    let locale = locale.canonical();
    let language = locale.language().unwrap_or_default();
    let region = locale.region().unwrap_or_default();
    [
        format!("{language}-{region}").to_ascii_lowercase(),
        language.to_owned(),
    ]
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
        let number = number * 10 + u64::from(digit.saturating_sub(b'0'));
        if number < LONG {
            number
        } else {
            number % LONG + LONG
        }
    })
}

#[cfg(test)]
mod tests;
