//! Writing a value as a locale does, with the data of ICU4X.
//!
//! Each kind of value has a feature of its own, because the data for it is far
//! larger than everything else here. Without it a number has plain digits, a
//! list has commas, and a date cannot be written.

#[cfg(any(feature = "numbers", feature = "lists", feature = "dates"))]
use icu_locale_core::Locale;

use fixed_decimal::Decimal;
use lunarlight_locale::Tag;

/// When the digits of a number are in groups, as in 1,000.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Grouping {
    /// When the locale does that.
    #[default]
    Auto,
    Always,
    Never,
    /// When the first group has two digits or more.
    Min2,
}

/// A locale as ICU4X knows it. What it does not know is written for no locale
/// in particular.
#[cfg(any(feature = "numbers", feature = "lists", feature = "dates"))]
pub(crate) fn icu(locale: &Tag) -> Locale {
    Locale::try_from_str(locale.canonical().as_str()).unwrap_or(Locale::UNKNOWN)
}

pub(crate) fn number(locale: &Tag, number: &Decimal, grouping: Grouping) -> String {
    let written = number.to_string();
    #[cfg(feature = "numbers")]
    let written = {
        use icu_decimal::DecimalFormatter;
        use icu_decimal::options::{DecimalFormatterOptions, GroupingStrategy};

        let grouping = match grouping {
            Grouping::Auto => GroupingStrategy::Auto,
            Grouping::Always => GroupingStrategy::Always,
            Grouping::Never => GroupingStrategy::Never,
            Grouping::Min2 => GroupingStrategy::Min2,
        };
        DecimalFormatter::try_new(icu(locale).into(), DecimalFormatterOptions::from(grouping))
            .map_or(written, |formatter| formatter.format(number).to_string())
    };
    #[cfg(not(feature = "numbers"))]
    let _ = (locale, grouping);
    written
}

/// A list: of things that all are (`and`), of which one is (`or`), or of parts
/// of one measure (`unit`).
pub(crate) fn list(locale: &Tag, items: &[String], style: &str) -> String {
    let written = items.join(", ");
    #[cfg(feature = "lists")]
    let written = {
        use icu_list::ListFormatter;
        use icu_list::options::ListFormatterOptions;

        let (locale, options) = (icu(locale).into(), ListFormatterOptions::default());
        let formatter = match style {
            "or" => ListFormatter::try_new_or(locale, options),
            "unit" => ListFormatter::try_new_unit(locale, options),
            _ => ListFormatter::try_new_and(locale, options),
        };
        formatter.map_or(written, |formatter| {
            formatter.format(items.iter()).to_string()
        })
    };
    #[cfg(not(feature = "lists"))]
    let _ = (locale, style);
    written
}
