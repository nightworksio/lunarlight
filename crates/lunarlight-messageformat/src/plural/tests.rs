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

fn written(samples: &[Sample]) -> Vec<String> {
    samples
        .iter()
        .map(|sample| {
            if sample.first == sample.last {
                sample.first.to_owned()
            } else {
                format!("{}~{}", sample.first, sample.last)
            }
        })
        .collect()
}

#[test]
fn each_category_has_cldr_s_samples() {
    let samples: Vec<_> = cardinal("ru").samples().collect();
    let (category, one) = &samples[0];
    assert_eq!(*category, Category::One);
    assert_eq!(
        written(&one.integers),
        ["1", "21", "31", "41", "51", "61", "71", "81"]
    );
    assert!(one.more_integers);
    assert_eq!(one.decimals, []);
    assert!(!one.more_decimals);
    let (category, other) = &samples[3];
    assert_eq!(*category, Category::Other);
    assert_eq!(other.integers, []);
    assert_eq!(written(&other.decimals)[0], "0.0~1.5");
    let english: Vec<_> = cardinal("en").samples().collect();
    assert_eq!(written(&english[0].1.integers), ["1"]);
    assert!(!english[0].1.more_integers);
}

#[test]
fn a_sample_written_with_an_exponent_is_left_out_and_says_there_are_more() {
    let french: Vec<_> = cardinal("fr").samples().collect();
    let (category, many) = &french[1];
    assert_eq!(*category, Category::Many);
    assert_eq!(written(&many.integers), ["1000000"]);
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
                let rules = PluralRules::of(kind, &locale);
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
