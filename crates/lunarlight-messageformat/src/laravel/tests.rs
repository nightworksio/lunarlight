use std::collections::BTreeSet;

use super::*;

/// The index Laravel's `getPluralIndex` gives a count in each of its
/// branches, written as its PHP is, in its order.
const SELECTOR: [fn(u64) -> usize; 14] = [
    |n| usize::from(n != 1),
    |n| usize::from(n != 0 && n != 1),
    |n| match (n % 10, n % 100) {
        (1, rest) if rest != 11 => 0,
        (2..=4, rest) if !(10..20).contains(&rest) => 1,
        _ => 2,
    },
    |n| match n {
        1 => 0,
        2..=4 => 1,
        _ => 2,
    },
    |n| match n {
        1 => 0,
        2 => 1,
        _ => 2,
    },
    |n| match (n % 10, n % 100) {
        (1, rest) if rest != 11 => 0,
        (2.., rest) if !(10..20).contains(&rest) => 1,
        _ => 2,
    },
    |n| match n % 100 {
        1 => 0,
        2 => 1,
        3 | 4 => 2,
        _ => 3,
    },
    |n| usize::from(n % 10 != 1),
    |n| match (n, n % 100) {
        (1, _) => 0,
        (0, _) | (_, 2..=10) => 1,
        (_, 11..=19) => 2,
        _ => 3,
    },
    |n| match (n, n % 10, n % 100) {
        (0, ..) => 0,
        (_, 1, rest) if rest != 11 => 1,
        _ => 2,
    },
    |n| match (n, n % 10, n % 100) {
        (1, ..) => 0,
        (_, 2..=4, rest) if !(12..=14).contains(&rest) => 1,
        _ => 2,
    },
    |n| match n {
        1 => 0,
        2 => 1,
        8 | 11 => 2,
        _ => 3,
    },
    |n| match (n, n % 100) {
        (1, _) => 0,
        (0, _) | (_, 1..=19) => 1,
        _ => 2,
    },
    |n| match (n, n % 100) {
        (0, _) => 0,
        (1, _) => 1,
        (2, _) => 2,
        (_, 3..=10) => 3,
        (_, 11..=99) => 4,
        _ => 5,
    },
];

#[test]
fn every_locale_laravel_names_has_the_rule_of_its_branch() {
    let firsts = [
        "af", "am", "be", "cs", "ga", "lt", "sl", "mk", "mt", "lv", "pl", "cy", "ro", "ar",
    ];
    let lasts = [
        "zu_ZA", "xbr", "uk_UA", "sk_SK", "ga_IE", "lt_LT", "sl_SI", "mk_MK", "mt_MT", "lv_LV",
        "pl_PL", "cy_GB", "ro_RO", "ar_YE",
    ];
    let sizes = [162, 28, 14, 4, 2, 2, 2, 2, 2, 2, 2, 2, 2, 20];
    let forms = [2, 2, 3, 3, 3, 3, 4, 2, 4, 3, 3, 4, 3, 6];
    assert_eq!(rules().count(), SELECTOR.len());
    // Every line after the first is a rule.
    assert_eq!(RULES.lines().skip(1).count(), SELECTOR.len());
    assert!(RULES.starts_with("laravel-message-selector "));
    for (branch, (named, rule)) in rules().enumerate() {
        let named: Vec<&str> = named.split(' ').collect();
        assert_eq!(named.first(), firsts.get(branch), "{branch}");
        assert_eq!(named.last(), lasts.get(branch), "{branch}");
        assert_eq!(Some(&named.len()), sizes.get(branch), "{branch}");
        for locale in named {
            let read = plural_forms(locale);
            assert_eq!(read.to_string(), rule, "{locale}");
            assert_eq!(Some(&read.nplurals()), forms.get(branch), "{locale}");
            let counts = (0..=300).chain([1000, 1001, 1002, 1011, 1_000_000, u64::MAX]);
            for count in counts {
                let index = SELECTOR.get(branch).map(|selector| selector(count));
                assert_eq!(Some(read.form(count)), index, "{locale} {count}");
                let value = read.evaluate(count).ok();
                assert_eq!(value, index.and_then(|index| u64::try_from(index).ok()));
            }
        }
    }
    let all: Vec<&str> = locales().collect();
    assert_eq!(all.len(), 246);
    assert_eq!(all.iter().collect::<BTreeSet<_>>().len(), 246);
    assert_eq!(all.first(), Some(&"af"));
    assert_eq!(all.last(), Some(&"ar_YE"));
}

#[test]
fn each_branch_turns_at_its_numbers() {
    let turns: [(&str, &[u64], &[usize]); 14] = [
        ("pt_BR", &[0, 1, 2], &[1, 0, 1]),
        ("fr", &[0, 1, 2], &[0, 0, 1]),
        (
            "ru",
            &[
                0, 1, 2, 4, 5, 9, 10, 11, 12, 14, 19, 20, 21, 22, 24, 25, 111, 112, 121,
            ],
            &[2, 0, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 0, 1, 1, 2, 2, 2, 0],
        ),
        ("cs", &[0, 1, 2, 4, 5, 21, 22], &[2, 0, 1, 1, 2, 2, 2]),
        ("ga", &[0, 1, 2, 3, 11, 12], &[2, 0, 1, 2, 2, 2]),
        (
            "lt",
            &[0, 1, 2, 9, 10, 11, 12, 19, 20, 21, 22, 29, 30, 111],
            &[2, 0, 1, 1, 2, 2, 2, 2, 2, 0, 1, 1, 2, 2],
        ),
        (
            "sl",
            &[0, 1, 2, 3, 4, 5, 100, 101, 102, 103, 104, 105],
            &[3, 0, 1, 2, 2, 3, 3, 0, 1, 2, 2, 3],
        ),
        ("mk", &[0, 1, 2, 10, 11, 21], &[1, 0, 1, 1, 0, 0]),
        (
            "mt",
            &[0, 1, 2, 10, 11, 19, 20, 100, 101, 102, 110, 111, 119, 120],
            &[1, 0, 1, 1, 2, 2, 3, 3, 3, 1, 1, 2, 2, 3],
        ),
        ("lv", &[0, 1, 2, 10, 11, 21, 111], &[0, 1, 2, 2, 2, 1, 2]),
        (
            "pl",
            &[0, 1, 2, 4, 5, 11, 12, 14, 15, 21, 22, 24, 25, 101, 112],
            &[2, 0, 1, 1, 2, 2, 2, 2, 2, 2, 1, 1, 2, 2, 2],
        ),
        (
            "cy",
            &[0, 1, 2, 3, 7, 8, 9, 10, 11, 12, 108],
            &[3, 0, 1, 3, 3, 2, 3, 3, 2, 3, 3],
        ),
        (
            "ro",
            &[0, 1, 2, 19, 20, 100, 101, 119, 120],
            &[1, 0, 1, 1, 2, 2, 1, 1, 2],
        ),
        (
            "ar",
            &[0, 1, 2, 3, 10, 11, 99, 100, 101, 102, 103, 110, 111],
            &[0, 1, 2, 3, 3, 4, 4, 5, 5, 5, 3, 3, 4],
        ),
    ];
    for (locale, counts, indexes) in turns {
        let forms = plural_forms(locale);
        let found: Vec<usize> = counts.iter().map(|count| forms.form(*count)).collect();
        assert_eq!(found, indexes, "{locale}");
    }
}

#[test]
fn a_locale_laravel_does_not_name_has_one_form() {
    for locale in [
        "", "ja", "zh_CN", "pt-BR", "pt_br", "PL", "pl ", "pt_AO", "p", "pl_PL_x",
    ] {
        let forms = plural_forms(locale);
        assert_eq!(forms.to_string(), "nplurals=1; plural=0;", "{locale:?}");
        assert_eq!([0, 1, 2, 5].map(|count| forms.form(count)), [0; 4]);
    }
}
