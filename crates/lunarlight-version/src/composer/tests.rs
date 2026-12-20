use super::*;

fn read(text: &str) -> Result<Composer, Error> {
    Composer::read(text, &Limits::default())
}

fn normalized(text: &str) -> String {
    read(text).unwrap().normalized().to_owned()
}

fn against(one: &str, two: &str) -> Standing {
    read(one).unwrap().against(&read(two).unwrap())
}

fn step(one: &str, two: &str) -> Step {
    read(one).unwrap().step(&read(two).unwrap())
}

#[test]
fn a_version_is_normalized_as_composer_normalizes_it() {
    let cases = [
        ("1.0.0", "1.0.0.0"),
        ("1.2.3.4", "1.2.3.4"),
        ("1.0.0RC1dev", "1.0.0.0-RC1-dev"),
        ("1.0.0-rC15-dev", "1.0.0.0-RC15-dev"),
        ("1.0.0.RC.15-dev", "1.0.0.0-RC15-dev"),
        ("1.0.0-rc1", "1.0.0.0-RC1"),
        ("1.0.0.pl3-dev", "1.0.0.0-patch3-dev"),
        ("1.0-dev", "1.0.0.0-dev"),
        ("0", "0.0.0.0"),
        ("10.4.13-beta", "10.4.13.0-beta"),
        ("10.4.13beta2", "10.4.13.0-beta2"),
        ("10.4.13beta.2", "10.4.13.0-beta2"),
        ("v1.13.11-beta.0", "1.13.11.0-beta0"),
        ("10.4.13-b", "10.4.13.0-beta"),
        ("10.4.13-b5", "10.4.13.0-beta5"),
        ("v1.0.0", "1.0.0.0"),
        ("V1.0", "1.0.0.0"),
        ("2010.01", "2010.01.0.0"),
        ("2010.01.02", "2010.01.02.0"),
        ("v20100102", "20100102"),
        ("2010-01-02", "2010.01.02"),
        ("2010-01-02.5", "2010.01.02.5"),
        ("20100102-203040", "20100102.203040"),
        ("20100102203040-10", "20100102203040.10"),
        ("20100102-203040-p1", "20100102.203040-patch1"),
        ("201903.0-p2", "201903.0-patch2"),
        ("123456.0.0", "123456.0.0"),
        ("1.0.0-beta.5+foo", "1.0.0.0-beta5"),
        ("1.0.0+foo", "1.0.0.0"),
        ("1.0.0-alpha.3.1+foo", "1.0.0.0-alpha3.1"),
        ("1.0.0-alpha-2.1-3+foo", "1.0.0.0-alpha2.1-3"),
        ("1.0.0-a2", "1.0.0.0-alpha2"),
        ("1.0.0B1", "1.0.0.0-beta1"),
        ("1.0.0+foo@dev", "1.0.0.0"),
        ("00.01.03.04", "00.01.03.04"),
        ("0700", "0700.0.0.0"),
        (" 1.0.0", "1.0.0.0"),
        ("1.0.0 ", "1.0.0.0"),
        ("1.0-Stable-dev", "1.0.0.0-stable-dev"),
        ("1.0-stable-dev", "1.0.0.0"),
    ];
    for (text, expected) in cases {
        assert_eq!(normalized(text), expected, "{text}");
        assert!(!read(text).unwrap().is_branch(), "{text}");
    }
}

#[test]
fn a_branch_is_normalized_and_one_named_by_numbers_is_a_version() {
    let branches = [
        ("dev-master", "dev-master"),
        ("master", "dev-master"),
        ("trunk", "dev-trunk"),
        ("default", "dev-default"),
        ("dev-feature-foo", "dev-feature-foo"),
        ("DEV-FOOBAR", "dev-FOOBAR"),
        ("dev-feature/foo", "dev-feature/foo"),
        ("dev-feature+issue-1", "dev-feature+issue-1"),
        ("dev-041.003", "dev-041.003"),
        ("dev-1.0.0-dev<1.0.5-dev", "dev-1.0.0-dev<1.0.5-dev"),
        ("dev-load-varnish@stable", "dev-load-varnish"),
        // Only a stability is a flag; any other `@` is part of the name.
        ("dev-load-varnish@nightly", "dev-load-varnish@nightly"),
    ];
    for (text, expected) in branches {
        let read = read(text).unwrap();
        assert_eq!(read.normalized(), expected, "{text}");
        assert!(read.is_branch() && read.is_pre_release(), "{text}");
    }
    let numbered = [
        ("1.x-dev", "1.9999999.9999999.9999999-dev"),
        ("1.0.*-dev", "1.0.9999999.9999999-dev"),
        ("v2.X-dev", "2.9999999.9999999.9999999-dev"),
        ("041.x-dev", "041.9999999.9999999.9999999-dev"),
        ("20100102.x-dev", "20100102.9999999.9999999.9999999-dev"),
        ("1.2.3.x.dev", "1.2.3.9999999-dev"),
        ("1.x.1-dev", "1.9999999.1.9999999-dev"),
    ];
    for (text, expected) in numbered {
        assert_eq!(normalized(text), expected, "{text}");
    }
}

#[test]
fn what_composer_does_not_read_is_refused() {
    for text in [
        "a",
        "1.0.0-meh",
        "1.0.0.0.0",
        "feature-foo",
        "1.0.1-SNAPSHOT",
        "1.0.0<1.0.5-dev",
        "foo-dev",
        "Master",
        "1.0.0+",
        "+1.0.0",
        "1.0.0-beta1,2",
        "1.0é",
        "1.y-dev",
        "1.2.3.4.5-dev",
        // A date takes no more than two short parts after its pairs.
        "2010.01.02.3.4.5",
    ] {
        assert!(matches!(read(text), Err(Error::Syntax { .. })), "{text}");
    }
    for text in ["dev-master as 1.0.0", "1.0.0+foo bar", "1.0\u{0}.0"] {
        assert!(matches!(read(text), Err(Error::Syntax { .. })), "{text:?}");
    }
    assert_eq!(read("1.0.0-meh"), Err(Error::Syntax { at: 5 }));
    // A date holds six parts of two digits after its year, and two of one
    // to three after those: one more is no date.
    assert_eq!(
        normalized("2010.01.02.03.04.05.06.07.08"),
        "2010.01.02.03.04.05.06.07.08"
    );
    assert!(matches!(
        read("2010.01.02.03.04.05.06.07.08.09"),
        Err(Error::Syntax { .. })
    ));
    // PHP's trim takes NUL off the ends as it takes space.
    assert_eq!(normalized("\u{0}1.0\u{0}"), "1.0.0.0");
    assert_eq!(read(""), Err(Error::Empty));
    assert_eq!(read(" \t"), Err(Error::Empty));
    // Too many digits for the first number of a version, so read as a date
    // of one number, which PHP does not hold.
    assert!(matches!(
        read("9223372036854775808"),
        Err(Error::TooLarge { .. })
    ));
    assert!(matches!(
        read("1.9223372036854775808"),
        Err(Error::TooLarge { .. })
    ));
    assert_eq!(
        normalized("1.9223372036854775807"),
        "1.9223372036854775807.0.0"
    );
    assert_eq!(
        Composer::read("1.0.0", &Limits::default().length(4)),
        Err(Error::TooLong { limit: 4 })
    );
}

#[test]
fn versions_are_ordered_as_version_compare_orders_them() {
    let chain = [
        "1.0.0-dev",
        "1.0.0-alpha1",
        "1.0.0-alpha2",
        "1.0.0-beta",
        "1.0.0-beta1",
        "1.0.0-beta1.2",
        "1.0.0-RC1",
        "1.0.0",
        "1.0.0-patch1",
        "1.0.1",
        "1.1",
        "1.9999999.9999999.9999999-dev",
        "2.0",
        "2010-01-02",
    ];
    for (index, one) in chain.iter().enumerate() {
        for (other, two) in chain.iter().enumerate() {
            let expected = Standing::from(index.cmp(&other));
            assert_eq!(against(one, two), expected, "{one} {two}");
        }
    }
    assert_eq!(against("1.0", "1.0.0.0"), Standing::Same);
    assert_eq!(against("01.0", "1.0"), Standing::Same);
    assert_eq!(against("1.0-b1", "1.0-beta1"), Standing::Same);
    assert_eq!(against("1.0-Stable", "1.0-dev"), Standing::Earlier);
    assert_eq!(against("2010.01.02", "2010.01.02.0"), Standing::Same);
    assert_eq!(against("2010-01-02", "2010.01.02.0"), Standing::Earlier);
    // A date has as many pieces as it is written with, so a word can meet a
    // number: a number is above every word of a pre-release.
    assert_eq!(against("20100102-beta", "20100102.1"), Standing::Earlier);
    assert_eq!(against("20100102.1", "20100102-beta"), Standing::Later);
}

#[test]
fn a_branch_is_ordered_against_nothing_but_itself() {
    assert_eq!(against("dev-main", "dev-main"), Standing::Same);
    assert_eq!(against("dev-main", "dev-other"), Standing::Untellable);
    assert_eq!(against("dev-main", "1.0"), Standing::Untellable);
    assert_eq!(against("1.0", "dev-main"), Standing::Untellable);
    assert_eq!(step("dev-main", "dev-main"), Step::Same);
    assert_eq!(step("dev-main", "1.0"), Step::Untellable);
}

#[test]
fn the_step_is_the_first_part_that_moved() {
    assert_eq!(step("1.0.0", "2.0.0"), Step::Major);
    assert_eq!(step("1.0.0", "1.1.0"), Step::Minor);
    assert_eq!(step("1.0.0", "1.0.1"), Step::Patch);
    assert_eq!(step("1.0.0.1", "1.0.0.2"), Step::Patch);
    assert_eq!(step("1.0.0-beta1", "1.0.0"), Step::PreRelease);
    assert_eq!(step("1.0.0-beta1", "1.0.0-beta2"), Step::PreRelease);
    assert_eq!(step("1.0.0", "1.0.0-dev"), Step::PreRelease);
    assert_eq!(step("1.0.0-patch1-dev", "1.0.0-patch1"), Step::PreRelease);
    assert_eq!(step("1.0.0", "1.0.0-patch1"), Step::Post);
    assert_eq!(step("1.0.0-p1", "1.0.0-patch2"), Step::Post);
    assert_eq!(step("1.0", "1.0.0"), Step::Same);
    assert_eq!(step("2010.01.02", "2010.01.02.5"), Step::Patch);
    assert_eq!(step("2010-01-02", "2010-01-02-5"), Step::Patch);
    assert_eq!(step("2010.01.02-beta", "2010.01.02.5"), Step::Patch);
    assert_eq!(step("2011.01.02", "2010.01.02"), Step::Major);
}

#[test]
fn a_pre_release_is_any_stability_but_stable() {
    let pre = |text: &str| read(text).unwrap().is_pre_release();
    assert!(pre("1.0-dev") && pre("1.0-alpha") && pre("1.0-b2") && pre("1.0-RC1"));
    assert!(!pre("1.0") && !pre("1.0-patch1") && !pre("1.0-stable"));
    assert_eq!(read("1.0-rc1").unwrap().to_string(), "1.0.0.0-RC1");
}

#[test]
fn a_word_is_ranked_by_the_special_form_it_starts_with() {
    let ranks = [
        ("dev", 0),
        ("alpha", 1),
        ("a", 1),
        ("beta", 2),
        ("b", 2),
        ("RC", 3),
        ("rc", 3),
        ("pl", 5),
        ("patch", 5),
        ("stable", -1),
        ("x", -1),
    ];
    for (word, expected) in ranks {
        assert_eq!(rank(word), expected, "{word}");
    }
}
