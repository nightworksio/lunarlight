//! What is wrong with a message that can be read: as a message of its
//! language, and as a translation.

use std::collections::{BTreeMap, BTreeSet};

use lunarlight_locale::Tag;

use crate::markup::{Mark, marks, unpaired};
use crate::number::is_number;
use crate::tree::{Expression, Key, Message, Operand, Part, Select, Span};
use crate::{Argument, Category, PluralRules};

/// Something about a message someone should look at.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Finding {
    /// What it is.
    pub kind: FindingKind,
    /// What it is about: the name of a category, an argument or a markup.
    pub name: String,
    /// Where that is. What is missing has the place it should be in, or the
    /// place the source has it.
    pub span: Span,
    /// Where the name is a slip of one there is, the one it most likely
    /// meant: for a key of a number that is no category, the category
    /// nearest it within `lunarlight-named`'s standard budget, `one` for
    /// `onw`.
    pub meant: Option<&'static str>,
}

/// Something about a message someone should look at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[non_exhaustive]
pub enum FindingKind {
    /// The language has this plural category, and there is no variant for it.
    MissingCategory,
    /// The language does not have this plural category, so its variant is
    /// never chosen.
    UnusedCategory,
    /// The variant is for a number, and this is neither one nor a category.
    BadVariantKey,
    /// The markup opens something that is not closed, or closes something
    /// that is not open.
    UnpairedMarkup,
    /// The source needs this argument, and the translation does not.
    MissingArgument,
    /// The translation needs this argument, and the source does not.
    UnknownArgument,
    /// The translation takes this argument for something else.
    OtherArgumentKind,
    /// The source has this markup, and the translation does not.
    MissingMarkup,
    /// The translation has this markup, and the source does not.
    UnknownMarkup,
}

impl FindingKind {
    /// The name the kind has in every language, in `snake_case`.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::MissingCategory => "missing_category",
            Self::UnusedCategory => "unused_category",
            Self::BadVariantKey => "bad_variant_key",
            Self::UnpairedMarkup => "unpaired_markup",
            Self::MissingArgument => "missing_argument",
            Self::UnknownArgument => "unknown_argument",
            Self::OtherArgumentKind => "other_argument_kind",
            Self::MissingMarkup => "missing_markup",
            Self::UnknownMarkup => "unknown_markup",
        }
    }
}

impl Message {
    /// What is wrong with the message in the language it is written in: its
    /// plural categories, and markup that is not paired.
    ///
    /// Tags in the text count as markup. A category needs no variant when
    /// there is one for each number it is for, such as `=1` in English.
    #[must_use]
    pub fn check(&self, locale: &Tag) -> Vec<Finding> {
        let mut checker = Checker {
            findings: Vec::new(),
            cardinal: PluralRules::cardinal(locale),
            ordinal: PluralRules::ordinal(locale),
            declared: BTreeMap::new(),
        };
        for declaration in self.declarations() {
            if let Some(numbers) = checker.numbers(&declaration.value) {
                checker.declared.insert(&declaration.name, numbers);
            }
        }
        checker.pattern(self.pattern());
        checker.findings
    }

    /// What is wrong with the message as a translation of `source`: its
    /// arguments, what it takes them for, and its markup.
    #[must_use]
    pub fn compare(&self, source: &Self) -> Vec<Finding> {
        let mut findings = Vec::new();
        let mut find = |kind, name: &str, span: &Span| {
            findings.push(Finding {
                kind,
                name: name.to_owned(),
                span: span.clone(),
                meant: None,
            });
        };
        let (needed, known) = (self.arguments(), source.arguments());

        for argument in &known {
            if named(&needed, &argument.name).is_none() {
                find(FindingKind::MissingArgument, &argument.name, &argument.span);
            }
        }
        for Argument { name, kinds, span } in &needed {
            match named(&known, name) {
                None => find(FindingKind::UnknownArgument, name, span),
                Some(known) if !kinds.is_subset(&known.kinds) => {
                    find(FindingKind::OtherArgumentKind, name, span);
                }
                Some(_) => {}
            }
        }
        let (needed, known) = (all_marks(self), all_marks(source));
        for (name, span) in &known {
            if !needed.contains_key(name) {
                find(FindingKind::MissingMarkup, name, span);
            }
        }
        for (name, span) in &needed {
            if !known.contains_key(name) {
                find(FindingKind::UnknownMarkup, name, span);
            }
        }
        findings
    }
}

/// The argument with this name, of arguments that are in order.
fn named<'a>(arguments: &'a [Argument], name: &str) -> Option<&'a Argument> {
    let found = arguments.binary_search_by(|argument| argument.name.as_str().cmp(name));
    arguments.get(found.ok()?)
}

/// Every markup of a message by its name, and where it is first.
fn all_marks(message: &Message) -> BTreeMap<&str, Span> {
    let mut all = Vec::new();
    let mut patterns = vec![message.pattern()];
    while let Some(pattern) = patterns.pop() {
        all.extend(
            marks(pattern)
                .into_iter()
                .map(|Mark { name, span, .. }| (name, span)),
        );
        patterns.extend(variants(pattern));
    }
    // In the order they are written, the first of each name is where it is
    // first.
    all.sort_by_key(|(_, span)| span.start);
    let mut found = BTreeMap::new();
    for (name, span) in all {
        found.entry(name).or_insert(span);
    }
    found
}

/// The patterns a pattern chooses between.
fn variants(pattern: &[Part]) -> impl Iterator<Item = &[Part]> {
    pattern
        .iter()
        .filter_map(|part| match part {
            Part::Select(select) => Some(&select.variants),
            _ => None,
        })
        .flatten()
        .map(|variant| variant.pattern.as_slice())
}

/// How a variant is chosen by a number.
#[derive(Clone, Copy)]
struct Numbers {
    /// No rules are for exactly a number, and no category.
    rules: Option<PluralRules>,
    /// The number is never a fraction.
    whole: bool,
}

struct Checker<'m> {
    findings: Vec<Finding>,
    cardinal: PluralRules,
    ordinal: PluralRules,
    declared: BTreeMap<&'m str, Numbers>,
}

impl<'m> Checker<'m> {
    /// How a variant is chosen by this, when it is a number.
    fn numbers(&self, expression: &Expression) -> Option<Numbers> {
        let Some(function) = &expression.function else {
            return match &expression.operand {
                Some(Operand::Variable(name)) => self.declared.get(name.as_str()).copied(),
                _ => None,
            };
        };
        let whole = match function.name.as_str() {
            "number" | "offset" | "percent" => false,
            "integer" => true,
            _ => return None,
        };
        let options = &function.options;
        let select = options.iter().find(|option| option.name == "select");
        let rules = match select.map(|option| &option.value) {
            Some(Operand::Literal(how)) if how == "exact" => None,
            Some(Operand::Literal(how)) if how == "ordinal" => Some(self.ordinal),
            _ => Some(self.cardinal),
        };
        Some(Numbers { rules, whole })
    }

    fn pattern(&mut self, pattern: &'m [Part]) {
        for mark in unpaired(&marks(pattern)) {
            self.find(FindingKind::UnpairedMarkup, mark.name, &mark.span);
        }
        for part in pattern {
            if let Part::Select(select) = part {
                for (at, selector) in select.selectors.iter().enumerate() {
                    if let Some(numbers) = self.numbers(selector) {
                        self.keys(select, at, numbers);
                    }
                }
            }
        }
        for variant in variants(pattern) {
            self.pattern(variant);
        }
    }

    /// Checks the keys for the selector that is at `at`.
    fn keys(&mut self, select: &Select, at: usize, numbers: Numbers) {
        let has: Vec<_> = numbers
            .rules
            .into_iter()
            .flat_map(PluralRules::categories)
            .collect();
        let mut seen = BTreeSet::new();
        for variant in &select.variants {
            let Some(Key::Literal(key)) = variant.keys.get(at) else {
                continue;
            };
            if !seen.insert(key.as_str()) || is_number(key) {
                continue;
            }
            match Category::named(key) {
                None => {
                    let meant = Category::nearest(key).map(Category::name);
                    self.find_meant(FindingKind::BadVariantKey, key, &variant.span, meant);
                }
                Some(category) if has.iter().all(|(known, _)| *known != category) => {
                    self.find(FindingKind::UnusedCategory, key, &variant.span);
                }
                Some(_) => {}
            }
        }
        for (category, number) in has {
            let fractions = numbers.whole && number.contains('.');
            let covered = seen.contains(number)
                && numbers
                    .rules
                    .is_some_and(|rules| covers(rules, category, &seen));
            let there = category == Category::Other || seen.contains(category.name());
            if !there && !covered && !fractions {
                self.find(FindingKind::MissingCategory, category.name(), &select.span);
            }
        }
    }

    fn find(&mut self, kind: FindingKind, name: &str, span: &Span) {
        self.find_meant(kind, name, span, None);
    }

    fn find_meant(
        &mut self,
        kind: FindingKind,
        name: &str,
        span: &Span,
        meant: Option<&'static str>,
    ) {
        self.findings.push(Finding {
            kind,
            name: name.to_owned(),
            span: span.clone(),
            meant,
        });
    }
}

/// Whether there is a key for each whole number of a category. A category
/// with a number in every hundred has one in the first two.
fn covers(rules: PluralRules, category: Category, seen: &BTreeSet<&str>) -> bool {
    (0..200_i64)
        .filter(|number| rules.category(&(*number).into()) == category)
        .all(|number| seen.contains(number.to_string().as_str()))
}
