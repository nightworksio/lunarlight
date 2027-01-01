use super::*;

fn cardinal(locale: &str) -> PluralRules {
    PluralRules::cardinal(&locale.parse().unwrap())
}

#[test]
fn a_locale_has_the_rules_of_its_region_or_of_its_language() {
    let portugal = cardinal("pt-PT");
    assert_ne!(portugal, cardinal("pt"));
    assert_eq!(portugal, cardinal("pt-Latn-AO"));
    assert_eq!(cardinal("pt-BR"), cardinal("pt"));
    assert_eq!(cardinal("iw"), cardinal("he"));
    let none = cardinal("und");
    assert_eq!(cardinal("x-ours"), none);
    assert_eq!(cardinal("tlh"), none);
    assert_eq!(cardinal("ja"), none);
    let categories: Vec<_> = none.categories().collect();
    assert_eq!(categories, [(Category::Other, "0")]);
    assert_ne!(PluralRules::ordinal(&"en".parse().unwrap()), cardinal("en"));
}

#[test]
fn the_categories_have_the_first_number_they_are_for() {
    let categories: Vec<_> = cardinal("cs").categories().collect();
    assert_eq!(
        categories,
        [
            (Category::One, "1"),
            (Category::Few, "2"),
            (Category::Many, "0.0"),
            (Category::Other, "0"),
        ]
    );
}

#[test]
fn a_long_number_is_judged_by_its_last_digits_and_is_not_a_small_one() {
    let category = |locale: &str, number: &str| cardinal(locale).category(&number.parse().unwrap());
    assert_eq!(category("ru", "1000000000000000000000021"), Category::One);
    assert_eq!(category("ru", "-1000000022"), Category::Few);
    assert_eq!(category("en", "1000000000001"), Category::Other);
    assert_eq!(category("af", "10000000001"), Category::Other);
    assert_eq!(digits("999999999"), 999_999_999);
    assert_eq!(digits("1000000000"), 1_000_000_000);
    assert_eq!(digits("98000000123"), 1_000_000_123);
}

#[test]
fn a_category_is_found_by_its_name() {
    for category in Category::ALL {
        assert_eq!(Category::named(category.name()), Some(category));
    }
    assert_eq!(Category::named("none"), None);
}

#[test]
fn categories_are_named_in_the_order_they_are_given() {
    let named = Category::names(&[Category::Other, Category::One, Category::Other]);
    assert_eq!(named, ["other", "one", "other"]);
    assert_eq!(Category::names(&[]), [""; 0]);
}

fn texts(samples: &[Sample]) -> Vec<String> {
    samples.iter().map(Sample::to_string).collect()
}

#[test]
fn each_category_has_cldr_s_samples() {
    let samples: Vec<_> = cardinal("ru").samples().collect();
    let (category, one) = &samples[0];
    assert_eq!(*category, Category::One);
    assert_eq!(
        texts(&one.integers),
        ["1", "21", "31", "41", "51", "61", "71", "81"]
    );
    assert!(one.more_integers);
    assert_eq!(one.decimals, []);
    assert!(!one.more_decimals);
    let (category, other) = &samples[3];
    assert_eq!(*category, Category::Other);
    assert_eq!(other.integers, []);
    assert_eq!(other.decimals[0].to_string(), "0.0~1.5");
    let english: Vec<_> = cardinal("en").samples().collect();
    assert_eq!(texts(&english[0].1.integers), ["1"]);
    assert!(!english[0].1.more_integers);
}

#[test]
fn a_sample_written_with_an_exponent_is_left_out_and_says_there_are_more() {
    let french: Vec<_> = cardinal("fr").samples().collect();
    let (category, many) = &french[1];
    assert_eq!(*category, Category::Many);
    assert_eq!(texts(&many.integers), ["1000000"]);
    assert!(many.more_integers);
    assert_eq!(many.decimals, []);
    assert!(many.more_decimals);
}

#[test]
fn every_sample_is_of_its_category() {
    for kind in ["cardinal", "ordinal"] {
        for (tags, _) in locales::every(kind) {
            for tag in tags.split(' ') {
                let locale: Tag = tag.parse().unwrap();
                let rules = PluralRules::of(kind, Some(&locale));
                for (category, samples) in rules.samples() {
                    assert!(samples.integers.len() <= 8 && samples.decimals.len() <= 8);
                    for sample in samples.integers.iter().chain(&samples.decimals) {
                        for number in [sample.first, sample.last] {
                            let number = number.parse().unwrap();
                            assert_eq!(rules.category(&number), category, "{tag} {number}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_rules_of_a_locale_written_as_text_are_those_of_its_tag_or_of_none() {
    assert_eq!(PluralRules::counting("pl"), cardinal("pl"));
    assert_eq!(PluralRules::counting("pt-PT"), cardinal("pt-PT"));
    assert_ne!(PluralRules::counting("pt-PT"), cardinal("pt"));
    assert_eq!(PluralRules::counting("not a tag"), cardinal("und"));
    assert_eq!(PluralRules::counting(""), cardinal("und"));
}

#[test]
fn a_whole_number_has_the_category_it_has_written() {
    let ends = [999_999, 1_000_000, 1_000_001, 999_999_999, 1_000_000_000];
    let long = [1_000_000_021, 1_100_000_000, 98_000_000_123, u64::MAX];
    for locale in ["en", "ru", "pl", "ar", "lv", "cy", "fr", "kw", "ja"] {
        let rules = cardinal(locale);
        for number in (0..=1200).chain(ends).chain(long) {
            let written = number.to_string().parse().unwrap();
            assert_eq!(
                rules.whole(number),
                rules.category(&written),
                "{locale} {number}"
            );
        }
    }
    assert_eq!(cardinal("ru").whole(1_000_000_021), Category::One);
    assert_eq!(cardinal("fr").whole(3_000_000_000), Category::Many);
    assert_eq!(cardinal("en").whole(1_000_000_001), Category::Other);
}

#[test]
fn what_the_rules_ask_of_a_whole_number_is_each_range_it_or_a_remainder_is_held_to() {
    let asked = |locale: &str| cardinal(locale).asked().collect::<Vec<_>>();
    assert_eq!(
        asked("pl"),
        [
            (0, 1, 1),
            (10, 2, 4),
            (100, 12, 14),
            (0, 1, 1),
            (10, 0, 1),
            (10, 5, 9),
            (100, 12, 14),
        ]
    );
    // What is asked of the digits of a fraction is left out.
    assert_eq!(
        asked("lv"),
        [(10, 0, 0), (100, 11, 19), (10, 1, 1), (100, 11, 11)]
    );
    assert_eq!(
        asked("ar"),
        [(0, 0, 0), (0, 1, 1), (0, 2, 2), (100, 3, 10), (100, 11, 99)]
    );
    assert_eq!(asked("ja"), []);
}

#[test]
fn a_whole_number_that_is_too_long_is_asked_what_its_end_is() {
    for (tags, _) in locales::every("cardinal") {
        let tag = tags.split(' ').next().unwrap();
        for (modulus, first, last) in cardinal(tag).asked() {
            assert_eq!(LONG.checked_rem(modulus).unwrap_or(0), 0, "{tag} {modulus}");
            assert!(first <= last && last < LONG, "{tag} {first}..{last}");
        }
    }
    assert_eq!(
        [0, LONG - 1, LONG, LONG + 7].map(long),
        [0, LONG - 1, LONG, LONG + 7]
    );
    assert_eq!(
        [2 * LONG, 2 * LONG + 7, u64::MAX].map(long),
        [LONG, LONG + 7, 1_709_551_615]
    );
}
