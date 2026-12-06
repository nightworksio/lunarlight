use super::*;
use Category::{Few, Many, One, Other, Two, Zero};

const RUSSIAN: &str = "nplurals=3; plural=(n%10==1 && n%100!=11 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 || n%100>=20) ? 1 : 2);";

fn mapping(value: &str, locale: &str) -> FormMapping {
    PluralForms::parse(value)
        .unwrap()
        .categories(&locale.parse().unwrap())
}

fn named(mapping: &FormMapping) -> Vec<Option<Category>> {
    (0..mapping.forms().len())
        .map(|form| mapping.category(form))
        .collect()
}

#[test]
fn each_form_has_its_category() {
    for (value, locale, forms) in [
        (RUSSIAN, "ru", vec![vec![One], vec![Few], vec![Many]]),
        (RUSSIAN, "sr-Latn", vec![vec![One], vec![Few], vec![Other]]),
        (
            "nplurals=2; plural=n != 1;",
            "en",
            vec![vec![One], vec![Other]],
        ),
        ("nplurals=1; plural=0;", "ja", vec![vec![Other]]),
        (
            "nplurals=3; plural=(n==1) ? 0 : (n>=2 && n<=4) ? 1 : 2;",
            "cs",
            vec![vec![One], vec![Few], vec![Other]],
        ),
        (
            "nplurals=3; plural=(n == 0 || n == 1) ? 0 : n != 0 && n % 1000000 == 0 ? 1 : 2;",
            "fr",
            vec![vec![One], vec![Many], vec![Other]],
        ),
        (
            "nplurals=6; plural=(n==0 ? 0 : n==1 ? 1 : n==2 ? 2 : n%100>=3 && n%100<=10 ? 3 : n%100>=11 ? 4 : 5);",
            "ar",
            vec![
                vec![Zero],
                vec![One],
                vec![Two],
                vec![Few],
                vec![Many],
                vec![Other],
            ],
        ),
    ] {
        let mapping = mapping(value, locale);
        assert_eq!(mapping.forms(), forms, "{locale}");
        let names: Vec<_> = forms.iter().map(|form| form.first().copied()).collect();
        assert_eq!(named(&mapping), names, "{locale}");
        assert!(mapping.agrees(), "{locale}: {:?}", mapping.findings());
    }
}

#[test]
fn a_form_for_several_categories_is_named_other_when_other_is_among_them() {
    let french = mapping("nplurals=2; plural=(n > 1);", "fr");
    assert_eq!(french.forms(), [vec![One], vec![Many, Other]]);
    assert_eq!(named(&french), [Some(One), Some(Other)]);
    let shared = FormFinding::SharedForm {
        form: 1,
        categories: vec![Many, Other],
    };
    assert_eq!(french.findings(), [shared]);
    assert!(!french.agrees());
    let russian = mapping("nplurals=2; plural=n%10==1 && n%100!=11 ? 0 : 1;", "ru");
    assert_eq!(russian.forms(), [vec![One], vec![Few, Many]]);
    assert_eq!(named(&russian), [Some(One), None]);
    assert_eq!(russian.category(2), None);
}

#[test]
fn a_category_in_several_forms_names_none_of_them() {
    let english = mapping("nplurals=3; plural=n == 1 ? 0 : n == 2 ? 1 : 2;", "en");
    assert_eq!(english.forms(), [vec![One], vec![Other], vec![Other]]);
    assert_eq!(named(&english), [Some(One), None, None]);
    let split = FormFinding::SplitCategory {
        category: Other,
        forms: vec![1, 2],
    };
    assert_eq!(english.findings(), [split]);
    let unknown = mapping("nplurals=2; plural=n != 1;", "tlh");
    assert_eq!(unknown.forms(), [vec![Other], vec![Other]]);
    assert_eq!(named(&unknown), [None, None]);
}

#[test]
fn a_form_no_count_goes_in_is_found() {
    let english = mapping("nplurals=3; plural=n != 1;", "en");
    assert_eq!(english.forms(), [vec![One], vec![Other], vec![]]);
    assert_eq!(english.findings(), [FormFinding::UnusedForm { form: 2 }]);
    assert_eq!(named(&english), [Some(One), Some(Other), None]);
}

#[test]
fn a_count_gettext_puts_in_the_first_form_is_found_once() {
    let english = mapping("nplurals=2; plural=n;", "en");
    assert_eq!(english.forms(), [vec![Other], vec![One]]);
    let found = FormFinding::OutOfRange { count: 2, value: 2 };
    assert_eq!(english.findings(), [found]);
    let divided = mapping(
        "nplurals=2; plural=n == 3 ? 1 / 0 : n == 2 ? n - 3 : 0;",
        "en",
    );
    assert_eq!(divided.forms(), [vec![One, Other], vec![]]);
    let findings = [
        FormFinding::Unevaluable {
            count: 3,
            error: EvaluationError::DivisionByZero,
        },
        FormFinding::OutOfRange {
            count: 2,
            value: u64::MAX,
        },
        FormFinding::SharedForm {
            form: 0,
            categories: vec![One, Other],
        },
        FormFinding::UnusedForm { form: 1 },
    ];
    assert_eq!(divided.findings(), findings);
}

#[test]
fn a_count_past_a_thousand_is_counted_when_cldr_names_its_category_by_it() {
    let breton = mapping("nplurals=2; plural=n % 1000000 == 0 && n != 0;", "br");
    assert_eq!(breton.forms(), [vec![One, Two, Few, Other], vec![Many]]);
    let english = mapping("nplurals=2; plural=n % 1000000 == 0 && n != 0;", "en");
    assert_eq!(english.forms(), [vec![One, Other], vec![]]);
}

#[test]
fn each_finding_has_a_name() {
    let findings = [
        (
            FormFinding::Unevaluable {
                count: 0,
                error: EvaluationError::TooDeep,
            },
            "unevaluable",
        ),
        (
            FormFinding::OutOfRange { count: 0, value: 9 },
            "out_of_range",
        ),
        (FormFinding::UnusedForm { form: 0 }, "unused_form"),
        (
            FormFinding::SharedForm {
                form: 0,
                categories: vec![],
            },
            "shared_form",
        ),
        (
            FormFinding::SplitCategory {
                category: Other,
                forms: vec![],
            },
            "split_category",
        ),
    ];
    for (finding, name) in findings {
        assert_eq!(finding.name(), name);
    }
}
