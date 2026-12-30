use super::*;

fn read(text: &str) -> Result<Pep440, Error> {
    Pep440::read(text, &Limits::default())
}

fn normalized(text: &str) -> String {
    read(text).unwrap().to_string()
}

fn step(one: &str, two: &str) -> Step {
    read(one).unwrap().step(&read(two).unwrap())
}

#[test]
fn the_specification_s_ordering_example_is_in_order() {
    // "Summary of permitted suffixes and relative ordering".
    let chain = [
        "1.dev0",
        "1.0.dev456",
        "1.0a1",
        "1.0a2.dev456",
        "1.0a12.dev456",
        "1.0a12",
        "1.0b1.dev456",
        "1.0b2",
        "1.0b2.post345.dev456",
        "1.0b2.post345",
        "1.0rc1.dev456",
        "1.0rc1",
        "1.0",
        "1.0+abc.5",
        "1.0+abc.7",
        "1.0+5",
        "1.0.post456.dev34",
        "1.0.post456",
        "1.0.15",
        "1.1.dev1",
        "1!0.1",
    ];
    for (index, one) in chain.iter().enumerate() {
        for (other, two) in chain.iter().enumerate() {
            let expected = Standing::from(index.cmp(&other));
            let standing = read(one).unwrap().against(&read(two).unwrap());
            assert_eq!(standing, expected, "{one} {two}");
        }
    }
}

#[test]
fn every_spelling_is_normalized_as_the_specification_says() {
    let cases = [
        ("1.0", "1.0"),
        ("v1.0", "1.0"),
        ("V1.0", "1.0"),
        ("  1.0\n", "1.0"),
        ("0!1.0", "1.0"),
        ("2!1.0", "2!1.0"),
        ("01.002", "1.2"),
        ("1.0a", "1.0a0"),
        ("1.0alpha1", "1.0a1"),
        ("1.0-beta.2", "1.0b2"),
        ("1.0_c_3", "1.0rc3"),
        ("1.0pre4", "1.0rc4"),
        ("1.0preview5", "1.0rc5"),
        ("1.0RC6", "1.0rc6"),
        ("1.0a.", "1.0a0"),
        ("1.0-1", "1.0.post1"),
        ("1.0post", "1.0.post0"),
        ("1.0.rev2", "1.0.post2"),
        ("1.0-r_3", "1.0.post3"),
        ("1.0dev", "1.0.dev0"),
        ("1.0-dev-7", "1.0.dev7"),
        ("1.0a1-1", "1.0a1.post1"),
        ("1.0+Ubuntu-1", "1.0+ubuntu.1"),
        ("1.0+abc_007.x", "1.0+abc.7.x"),
        (
            "1!2.0.0rc1.post2.dev3+local.1",
            "1!2.0.0rc1.post2.dev3+local.1",
        ),
    ];
    for (text, expected) in cases {
        assert_eq!(normalized(text), expected, "{text:?}");
    }
}

#[test]
fn what_pep_440_does_not_write_is_refused() {
    for text in [
        "a",
        "1.0+",
        "1.0+.a",
        "1.0+a..b",
        "1.0.",
        "1..0",
        "1.0-",
        "1.0a1a2",
        "1.0 a1",
        "!1.0",
        "1.0.post1-1",
        "1.0dev1.post1",
        "1.0é",
        "1.0+é",
        "v",
        "1.0\u{2003}x",
    ] {
        assert!(matches!(read(text), Err(Error::Syntax { .. })), "{text:?}");
    }
    assert_eq!(read("1.0x"), Err(Error::Syntax { at: 3 }));
    assert_eq!(read("  1.0x"), Err(Error::Syntax { at: 5 }));
    assert_eq!(read(""), Err(Error::Empty));
    assert_eq!(read(" \u{2003}\u{1c}"), Err(Error::Empty));
    assert_eq!(
        read("\u{1f}1.0\u{a0}").map(|read| read.to_string()),
        Ok("1.0".to_owned())
    );
    assert_eq!(read("18446744073709551616"), Err(Error::TooLarge { at: 0 }));
    assert_eq!(
        read("1.0+18446744073709551616"),
        Err(Error::TooLarge { at: 4 })
    );
    assert_eq!(
        Pep440::read("1.0.0", &Limits::default().length(4)),
        Err(Error::TooLong { limit: 4 })
    );
}

#[test]
fn a_version_is_read_into_its_parts() {
    let read = read("1!2.3.4a5.post6.dev7+x.8").unwrap();
    assert_eq!(read.epoch(), 1);
    assert_eq!(read.release(), [2, 3, 4]);
    assert_eq!(read.pre_release(), Some(("a", 5)));
    assert_eq!(read.post_release(), Some(6));
    assert_eq!(read.dev_release(), Some(7));
    assert_eq!(read.local().as_deref(), Some("x.8"));
    assert!(read.is_pre_release());
    let release = super::Pep440::read("1.0.post1", &Limits::default()).unwrap();
    assert!(!release.is_pre_release());
    assert_eq!(release.local(), None);
    let dev = super::Pep440::read("1.0.dev1", &Limits::default()).unwrap();
    assert!(dev.is_pre_release());
}

#[test]
fn trailing_zeros_and_spellings_are_the_same_version() {
    let same = |one: &str, two: &str| read(one).unwrap().against(&read(two).unwrap());
    assert_eq!(same("1.0", "1.0.0"), Standing::Same);
    assert_eq!(same("1.0alpha", "1.0a0"), Standing::Same);
    assert_eq!(same("1.0+007", "1.0+7"), Standing::Same);
    assert_eq!(same("1.0+a", "1.0+A"), Standing::Same);
    assert_eq!(same("1.0+a.1", "1.0+a"), Standing::Later);
    assert_eq!(same("1.0+1", "1.0+a"), Standing::Later);
    assert_eq!(same("1.0+b", "1.0+a"), Standing::Later);
}

#[test]
fn the_step_is_the_first_part_that_moved_in_the_order_versions_compare() {
    assert_eq!(step("1!1.0", "2!1.0"), Step::Epoch);
    assert_eq!(step("1.0", "2.0"), Step::Major);
    assert_eq!(step("1.0", "1.1"), Step::Minor);
    assert_eq!(step("1.0", "1.0.1"), Step::Patch);
    assert_eq!(step("1.0.0.1", "1.0.0.2"), Step::Patch);
    assert_eq!(step("1.0a1", "1.0"), Step::PreRelease);
    assert_eq!(step("1.0.dev1", "1.0"), Step::PreRelease);
    assert_eq!(step("1.0", "1.0.post1"), Step::Post);
    assert_eq!(step("1.0.post1.dev1", "1.0.post2"), Step::Post);
    assert_eq!(step("1.0+a", "1.0+b"), Step::Build);
    assert_eq!(step("1.0", "1.0.0"), Step::Same);
    assert_eq!(step("1.0+007", "1.0+7"), Step::Same);
}

#[test]
fn equal_is_the_normalized_form_and_against_is_order() {
    let one = read("1.0").unwrap();
    let two = read("1.0.0").unwrap();
    assert_ne!(one, two);
    assert_eq!(one.against(&two), Standing::Same);
    assert_eq!(read("1.0").unwrap(), read("1.0").unwrap());
}
