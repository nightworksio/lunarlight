//! `lunarlight_messageformat::PluralForms` reads any text, alone or as a PO
//! header, without stopping the process, and what it reads keeps what the
//! crate says of it.
//!
//! The first byte of the input says which language the forms are matched
//! with and how many there are, and the rest is read three ways: as the
//! value of the field, as a PO header, and as the expression alone, after
//! `nplurals=` and that number, so that most inputs reach what is done with
//! an expression that was read. A text that is refused says where, in a span
//! that lies within the text on the boundaries of its characters. Forms that
//! are read are written back and read again as the same, choose a form below
//! `nplurals` for every count, the value of the expression where it has one,
//! and are matched with the categories of the language: one list for each
//! form, every whole-number category of the language in at least one, and
//! no finding exactly where they agree.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_locale::Tag;
use lunarlight_messageformat::{PluralForms, PluralFormsError, PluralRules};

/// Languages with every kind of plural rule, and one CLDR knows nothing of.
const LOCALES: &[&str] = &[
    "en", "fr", "ar", "he", "ja", "ru", "pl", "cy", "ga", "lt", "lv", "br", "pt-PT", "tlh",
];

/// Counts that the rules of those languages tell apart, and the largest.
const COUNTS: &[u64] = &[
    0,
    1,
    2,
    3,
    5,
    7,
    11,
    12,
    21,
    22,
    100,
    101,
    111,
    1_000_000,
    u64::MAX,
];

fuzz_target!(|data: &[u8]| {
    let Some((first, rest)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(rest) else {
        return;
    };
    let locale = LOCALES[usize::from(*first) % LOCALES.len()];
    let locale: Tag = locale.parse().expect("each is a tag");

    if let Some(forms) = read(text, PluralForms::parse(text)) {
        held(&forms, &locale);
    }
    if let Some(Some(forms)) = read(text, PluralForms::from_header(text)) {
        held(&forms, &locale);
    }
    let nplurals = 1 + usize::from(*first) % PluralForms::MOST_FORMS;
    let value = format!("nplurals={nplurals}; plural={text}");
    if let Some(forms) = read(&value, PluralForms::parse(&value)) {
        assert_eq!(forms.nplurals(), nplurals);
        held(&forms, &locale);
    }
});

/// What was read, after its error, if any, was found to be in its place.
fn read<T>(text: &str, read: Result<T, PluralFormsError>) -> Option<T> {
    read.map_err(|error| {
        let span = &error.span();
        assert!(span.start <= span.end && span.end <= text.len(), "{span:?}");
        assert!(text.is_char_boundary(span.start) && text.is_char_boundary(span.end));
        assert!(!error.kind().is_empty());
        let _ = error.to_string();
    })
    .ok()
}

fn held(forms: &PluralForms, locale: &Tag) {
    let nplurals = forms.nplurals();
    assert!((1..=PluralForms::MOST_FORMS).contains(&nplurals));
    let written = forms.to_string();
    assert_eq!(
        PluralForms::parse(&written).as_ref(),
        Ok(forms),
        "{written}"
    );

    for &count in COUNTS {
        let form = forms.form(count);
        assert!(form < nplurals);
        match forms.evaluate(count) {
            Ok(value) if value < nplurals as u64 => assert_eq!(form as u64, value),
            _ => assert_eq!(form, 0),
        }
    }

    let mapping = forms.categories(locale);
    assert_eq!(mapping.forms().len(), nplurals);
    for (category, first) in PluralRules::cardinal(locale).categories() {
        if first.parse::<u64>().is_ok() {
            assert!(
                mapping.forms().iter().any(|form| form.contains(&category)),
                "{category:?}"
            );
        }
    }
    let mut named = Vec::new();
    for (form, categories) in mapping.forms().iter().enumerate() {
        let category = mapping.category(form);
        if let Some(category) = category {
            assert!(categories.contains(&category));
            assert!(!named.contains(&category), "{category:?} names two forms");
            named.push(category);
        }
        if mapping.agrees() {
            assert_eq!(categories.len(), 1);
            assert_eq!(category, categories.first().copied());
        }
    }
}
