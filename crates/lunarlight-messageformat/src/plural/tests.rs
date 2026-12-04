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
    let none = PluralRules("other 0");
    assert_eq!(cardinal("x-ours"), none);
    assert_eq!(cardinal("tlh"), none);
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
