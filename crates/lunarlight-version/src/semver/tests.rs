use super::*;

fn read(text: &str) -> Result<SemVer, Error> {
    SemVer::read(text, &Limits::default())
}

fn version(text: &str) -> SemVer {
    read(text).unwrap()
}

#[test]
fn the_specification_s_precedence_example_is_in_order() {
    // Section 11: 1.0.0-alpha < 1.0.0-alpha.1 < 1.0.0-alpha.beta < 1.0.0-beta
    // < 1.0.0-beta.2 < 1.0.0-beta.11 < 1.0.0-rc.1 < 1.0.0.
    let chain = [
        "1.0.0-alpha",
        "1.0.0-alpha.1",
        "1.0.0-alpha.beta",
        "1.0.0-beta",
        "1.0.0-beta.2",
        "1.0.0-beta.11",
        "1.0.0-rc.1",
        "1.0.0",
        "2.0.0",
        "2.1.0",
        "2.1.1",
    ];
    for (index, one) in chain.iter().enumerate() {
        for (other, two) in chain.iter().enumerate() {
            let expected = Standing::from(index.cmp(&other));
            assert_eq!(version(one).against(&version(two)), expected, "{one} {two}");
        }
    }
}

#[test]
fn build_metadata_does_not_order_but_is_a_step() {
    let one = version("1.0.0-alpha+001");
    let two = version("1.0.0-alpha+exp.sha.5114f85");
    assert_eq!(one.against(&two), Standing::Same);
    assert_eq!(one.step(&two), Step::Build);
    assert_eq!(one.build(), ["001"]);
    assert_eq!(two.build(), ["exp", "sha", "5114f85"]);
    assert_eq!(
        version("1.0.0+21AF26D3----117B344092BD").build(),
        ["21AF26D3----117B344092BD"]
    );
}

#[test]
fn the_step_is_the_first_part_that_moved() {
    let step = |one: &str, two: &str| version(one).step(&version(two));
    assert_eq!(step("1.2.3", "2.0.0"), Step::Major);
    assert_eq!(step("1.2.3", "1.3.0"), Step::Minor);
    assert_eq!(step("1.2.3", "1.2.4"), Step::Patch);
    assert_eq!(step("1.2.3-rc.1", "1.2.3"), Step::PreRelease);
    assert_eq!(step("1.2.3-rc.1", "1.2.3-rc.2"), Step::PreRelease);
    assert_eq!(step("1.2.3", "1.2.3"), Step::Same);
}

#[test]
fn a_version_is_read_into_its_parts_and_written_as_it_was() {
    let read = version("1.0.0-x.7.z.92+build.1-a");
    assert_eq!((read.major(), read.minor(), read.patch()), (1, 0, 0));
    let numbers = version("4.5.6");
    assert_eq!(
        (numbers.major(), numbers.minor(), numbers.patch()),
        (4, 5, 6)
    );
    assert_eq!(read.pre_release(), ["x", "7", "z", "92"]);
    assert_eq!(read.build(), ["build", "1-a"]);
    assert!(read.is_pre_release());
    assert!(!version("1.0.0").is_pre_release());
    assert_eq!(read.to_string(), "1.0.0-x.7.z.92+build.1-a");
    assert_eq!(version("1.0.0-0.3.7").pre_release(), ["0", "3", "7"]);
    assert_eq!(version("1.0.0--").pre_release(), ["-"]);
    assert_eq!(version("1.0.0-0A").pre_release(), ["0A"]);
    assert_eq!(version("1.0.0+0.01").build(), ["0", "01"]);
    let largest = version("18446744073709551615.0.0");
    assert_eq!(largest.major(), u64::MAX);
}

#[test]
fn numeric_identifiers_compare_by_value_however_long_and_below_words() {
    let order = |one: &str, two: &str| version(one).precedence(&version(two));
    assert_eq!(
        order(
            "1.0.0-99999999999999999999999",
            "1.0.0-100000000000000000000000"
        ),
        Ordering::Less
    );
    assert_eq!(order("1.0.0-9", "1.0.0-10"), Ordering::Less);
    assert_eq!(order("1.0.0-999", "1.0.0-a"), Ordering::Less);
    assert_eq!(order("1.0.0-B", "1.0.0-a"), Ordering::Less);
    assert_eq!(order("1.0.0-a-b", "1.0.0-a"), Ordering::Greater);
}

#[test]
fn what_the_grammar_does_not_allow_is_refused_and_where() {
    let refused = [
        ("", Error::Empty),
        ("1", Error::Syntax { at: 1 }),
        ("1.2", Error::Syntax { at: 3 }),
        ("1.2.3.4", Error::Syntax { at: 5 }),
        ("v1.2.3", Error::Syntax { at: 0 }),
        (" 1.2.3", Error::Syntax { at: 0 }),
        ("1.2.3 ", Error::Syntax { at: 5 }),
        ("1..3", Error::Syntax { at: 2 }),
        ("1.2.x", Error::Syntax { at: 4 }),
        ("01.2.3", Error::LeadingZero { at: 0 }),
        ("1.02.3", Error::LeadingZero { at: 2 }),
        ("1.2.03", Error::LeadingZero { at: 4 }),
        ("1.2.3-01", Error::LeadingZero { at: 6 }),
        ("1.2.3-a.01", Error::LeadingZero { at: 8 }),
        ("1.2.3-", Error::Syntax { at: 6 }),
        ("1.2.3+", Error::Syntax { at: 6 }),
        ("1.2.3-a..b", Error::Syntax { at: 8 }),
        ("1.2.3-a_b", Error::Syntax { at: 7 }),
        ("1.2.3+a+b", Error::Syntax { at: 7 }),
        ("1.2.3-é", Error::Syntax { at: 6 }),
        ("18446744073709551616.0.0", Error::TooLarge { at: 0 }),
        ("-1.2.3", Error::Syntax { at: 0 }),
    ];
    for (text, error) in refused {
        assert_eq!(read(text), Err(error), "{text:?}");
    }
    assert_eq!(
        SemVer::read("1.2.3", &Limits::default().length(4)),
        Err(Error::TooLong { limit: 4 })
    );
}

#[test]
fn equal_is_what_is_written_and_against_is_precedence() {
    let one = version("1.0.0+a");
    let two = version("1.0.0+b");
    assert_ne!(one, two);
    assert_eq!(one.against(&two), Standing::Same);
}
