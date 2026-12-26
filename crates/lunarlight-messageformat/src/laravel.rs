//! Laravel's plain messages: the forms its translator chooses between for a
//! count, by the table of its own it has for each locale, the segments of a
//! message, and what their conditions cover of a locale's categories.
//!
//! Laravel writes the forms of a message in one line, with `|` between
//! them, and `trans_choice` takes one by the count. Which one is said by
//! its `MessageSelector`, which has a rule for each locale it names and
//! takes the first form in every other. The rules are not CLDR's: Laravel
//! has three forms for Croatian where CLDR names `one`, `few` and `other`,
//! and one form for Japanese by having no rule for it.
//!
//! A segment may begin with a condition, `{1}` or `[2,4]`, and one that
//! holds the count is taken before any index is asked. [`Choice`] reads a
//! message as `trans_choice` does, and [`Choice::coverage`] says which of
//! a locale's categories its conditions cover, and the first count that
//! takes a segment written for others.
//!
//! It is Rust alone, as [`placeholder`](crate::placeholder) is: the PHP
//! extension and the TypeScript package do not carry it.

use crate::PluralForms;

mod choice;
mod coverage;

pub(crate) use choice::space;
pub use choice::{Choice, Condition, Segment};
pub use coverage::{ChoiceFinding, Coverage, Extent};

/// The rule of every locale Laravel names: on each line after the first,
/// which says what the table was written from, the locales, with a space
/// between them, a tab, and the rule as a `Plural-Forms` value, in the
/// order of Laravel's `MessageSelector::getPluralIndex`.
///
/// Laravel's rules are of the absolute value of a number, and of its whole
/// part where they take a remainder. A count is a whole number that is not
/// below 0, so each is written there as it is for one.
const RULES: &str = include_str!("../data/laravel.txt");

/// The locales of each rule, and the rule.
fn rules() -> impl Iterator<Item = (&'static str, &'static str)> {
    let rules = RULES.lines().skip(1);
    rules.filter_map(|line| line.split_once('\t'))
}

/// The rule of a locale Laravel has none for: one form, the first.
const ONE_FORM: &str = "nplurals=1; plural=0;";

/// The locales Laravel has a rule for, as it writes them: a language, or a
/// language and a region with `_` between them, such as `pt_BR`.
pub fn locales() -> impl Iterator<Item = &'static str> {
    rules().flat_map(|(locales, _)| locales.split(' '))
}

/// The forms Laravel chooses between for `locale`, and which of them goes
/// with a count: [`PluralForms::form`] is the index of the segment
/// `trans_choice` takes of a message whose segments have no condition.
///
/// The locale is matched as Laravel matches it, whole and with its case:
/// `pt_BR` has the rule of Portuguese, and `pt-BR`, `pt_br` and `pt_AO`,
/// which Laravel does not name, have one form, as every locale has that it
/// has no rule for. So do Japanese and Chinese, by having none.
///
/// [`PluralForms::categories`] then says which of CLDR's categories each
/// form is for in a locale, and where Laravel and CLDR disagree.
///
/// ```
/// use lunarlight_messageformat::laravel;
///
/// let polish = laravel::plural_forms("pl");
/// assert_eq!(polish.nplurals(), 3);
/// assert_eq!([1, 2, 5, 22].map(|count| polish.form(count)), [0, 1, 2, 1]);
/// assert_eq!(laravel::plural_forms("pt-BR").nplurals(), 1);
/// ```
///
/// Reference: `Illuminate\Translation\MessageSelector` of
/// <https://github.com/laravel/framework>.
#[must_use]
pub fn plural_forms(locale: &str) -> PluralForms {
    let named = |(locales, _): &(&str, &str)| locales.split(' ').any(|named| named == locale);
    let rule = rules().find(named).map_or(ONE_FORM, |(_, rule)| rule);
    PluralForms::parse(rule).unwrap_or_default()
}

#[cfg(test)]
mod tests;
