//! Which CLDR categories the forms of a `Plural-Forms` header are for.

use std::collections::BTreeMap;

use lunarlight_locale::Tag;

use super::{EvaluationError, PluralForms};
use crate::{Category, Number, PluralRules};

/// The counts the forms are matched by: each from 0 to this.
const COUNTED: i64 = 1000;

/// Which CLDR categories each form of a header is for in a locale, and where
/// the two disagree.
///
/// gettext numbers the forms of a message, and CLDR names them. The two are
/// matched by counting: each count from 0 to 1000, which is what `msgfmt`
/// checks a header with, and the first whole number CLDR gives for each of
/// the locale's categories, such as the million of `many` in French. Each
/// count goes in the form gettext chooses for it and has the category CLDR
/// gives it, and so the form is for that category.
///
/// A count is whole, so a category for fractions alone, such as Czech `many`,
/// is the category of no form.
///
/// ```
/// use lunarlight_messageformat::{Category, PluralForms};
///
/// let french = PluralForms::parse("nplurals=2; plural=(n > 1);")?;
/// let mapping = french.categories(&"fr".parse()?);
/// assert_eq!(
///     mapping.forms(),
///     [vec![Category::One], vec![Category::Many, Category::Other]]
/// );
/// assert_eq!(mapping.category(1), Some(Category::Other));
/// assert!(!mapping.agrees());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormMapping {
    forms: Vec<Vec<Category>>,
    findings: Vec<FormFinding>,
}

/// Where a header and CLDR disagree.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormFinding {
    /// The expression has no value for this count, the first of those
    /// counted, and gettext takes the first form.
    Unevaluable {
        /// The count.
        count: u64,
        /// Why.
        error: EvaluationError,
    },
    /// The value of the expression for this count, the first of those
    /// counted, is not below `nplurals`, and gettext takes the first form.
    OutOfRange {
        /// The count.
        count: u64,
        /// Its value.
        value: u64,
    },
    /// No count goes in this form.
    UnusedForm {
        /// The form.
        form: usize,
    },
    /// This form is for counts CLDR tells apart.
    SharedForm {
        /// The form.
        form: usize,
        /// Its categories.
        categories: Vec<Category>,
    },
    /// The counts of this category, which CLDR does not tell apart, go in
    /// several forms.
    SplitCategory {
        /// The category.
        category: Category,
        /// Its forms.
        forms: Vec<usize>,
    },
}

impl FormFinding {
    /// The name its kind has in every language, in `snake_case`.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Unevaluable { .. } => "unevaluable",
            Self::OutOfRange { .. } => "out_of_range",
            Self::UnusedForm { .. } => "unused_form",
            Self::SharedForm { .. } => "shared_form",
            Self::SplitCategory { .. } => "split_category",
        }
    }
}

impl PluralForms {
    /// Which CLDR cardinal categories of `locale` each form is for, and where
    /// the header and CLDR disagree. A locale CLDR has no rules for has
    /// `other` alone.
    #[must_use]
    pub fn categories(&self, locale: &Tag) -> FormMapping {
        let rules = PluralRules::cardinal(locale);
        let firsts = rules
            .categories()
            .filter_map(|(_, first)| first.parse().ok());
        // A first number within the thousand is counted twice, which changes
        // nothing.
        let counts = (0..=COUNTED).chain(firsts);
        let mut forms = vec![Vec::new(); self.nplurals];
        let mut by_category: BTreeMap<Category, Vec<usize>> = BTreeMap::new();
        let mut unevaluable = None;
        let mut out_of_range = None;
        for count in counts {
            let category = rules.category(&Number::from(count));
            let count = count.unsigned_abs();
            match self.evaluate(count) {
                Err(error) => {
                    unevaluable.get_or_insert(FormFinding::Unevaluable { count, error });
                }
                Ok(value) if usize::try_from(value).is_ok_and(|value| value < self.nplurals) => {}
                Ok(value) => {
                    out_of_range.get_or_insert(FormFinding::OutOfRange { count, value });
                }
            }
            let form = self.form(count);
            add(forms.get_mut(form), category);
            add(Some(by_category.entry(category).or_default()), form);
        }
        let mut findings: Vec<_> = unevaluable.into_iter().chain(out_of_range).collect();
        for (form, categories) in forms.iter().enumerate() {
            match categories.len() {
                0 => findings.push(FormFinding::UnusedForm { form }),
                1 => {}
                _ => findings.push(FormFinding::SharedForm {
                    form,
                    categories: categories.clone(),
                }),
            }
        }
        for (category, forms) in by_category {
            if forms.len() > 1 {
                findings.push(FormFinding::SplitCategory { category, forms });
            }
        }
        FormMapping { forms, findings }
    }
}

/// Adds `item` to the sorted `items`, unless it is there.
fn add<T: Ord>(items: Option<&mut Vec<T>>, item: T) {
    if let Some(items) = items
        && let Err(at) = items.binary_search(&item)
    {
        items.insert(at, item);
    }
}

impl FormMapping {
    /// The categories of each form, in the order of [`Category::ALL`].
    #[must_use]
    pub fn forms(&self) -> &[Vec<Category>] {
        &self.forms
    }

    /// The one category that names a form, as a variant of a message in
    /// `MessageFormat` would: its only one, or `other` when it is for several
    /// and `other` is among them, because a message's `other` is for every
    /// count no variant names. None for a form that is for several and not
    /// `other`, for no count, or whose name another form has too.
    #[must_use]
    pub fn category(&self, form: usize) -> Option<Category> {
        let name = |categories: &Vec<Category>| match categories.as_slice() {
            [only] => Some(*only),
            several if several.contains(&Category::Other) => Some(Category::Other),
            _ => None,
        };
        let named = name(self.forms.get(form)?)?;
        let mut others = self.forms.iter().enumerate().filter(|(at, _)| *at != form);
        let taken = others.any(|(_, categories)| name(categories) == Some(named));
        (!taken).then_some(named)
    }

    /// Where the header and CLDR disagree: first a count the expression has
    /// no value for and one whose value is too large, then each form for no
    /// count or for several categories, then each category in several forms.
    #[must_use]
    pub fn findings(&self) -> &[FormFinding] {
        &self.findings
    }

    /// Whether the header and CLDR agree: each form is for one category, each
    /// category in one form, and every count has a form.
    #[must_use]
    pub fn agrees(&self) -> bool {
        self.findings.is_empty()
    }
}

#[cfg(test)]
mod tests;
