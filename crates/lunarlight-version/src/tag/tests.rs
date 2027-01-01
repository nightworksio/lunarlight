use super::*;

fn tag(text: &str) -> Tag {
    Tag::read(text, &Limits::default()).unwrap()
}

fn against(one: &str, two: &str) -> Standing {
    tag(one).against(&tag(two))
}

fn step(one: &str, two: &str) -> Step {
    tag(one).step(&tag(two))
}

#[test]
fn two_tags_of_one_release_with_different_suffixes_are_not_ordered() {
    assert_eq!(against("4.0.15-ls123", "4.0.15"), Standing::Untellable);
    assert_eq!(
        against("4.0.20.3014-ls326", "4.0.20.3014-ls327"),
        Standing::Untellable
    );
    assert_eq!(against("4.0", "4.0.0"), Standing::Same);
    assert_eq!(step("4.0.15-ls123", "4.0.15-ls124"), Step::Build);
}

#[test]
fn two_builds_of_one_release_are_ordered_by_the_form_the_caller_names() {
    let form = TagForm::new("{version}-ls{build}").unwrap();
    let built = |one: &str, two: &str| tag(one).against_by(&tag(two), &form);
    assert_eq!(built("4.0.15-ls123", "4.0.15-ls124"), Standing::Earlier);
    assert_eq!(built("4.0.15-ls100", "4.0.15-ls99"), Standing::Later);
    assert_eq!(built("4.0.15-ls0123", "4.0.15-ls123"), Standing::Same);
    assert_eq!(built("4.0-ls2", "v4.0.0-ls1"), Standing::Later);
    // The release comes first, whatever the builds.
    assert_eq!(built("4.0.16-ls1", "4.0.15-ls124"), Standing::Later);
    assert_eq!(built("4.0.15-ls124", "4.0.16-r1"), Standing::Earlier);
    // One of the two alone is of the form, on either side.
    assert_eq!(built("4.0.15-ls123", "4.0.15"), Standing::Untellable);
    assert_eq!(built("4.0.15", "4.0.15-ls123"), Standing::Untellable);
    assert_eq!(built("4.0.15-ls123", "4.0.15-r124"), Standing::Untellable);
    // What stands without a form stands with one.
    assert_eq!(built("4.0.15-r1", "4.0.15-r1"), Standing::Same);
    assert_eq!(built("v4.0.15-r1", "4.0.15-r1"), Standing::Same);
    assert_eq!(built("latest-ls1", "latest-ls2"), Standing::Untellable);
}

#[test]
fn a_form_of_several_numbers_orders_by_the_first_that_differs() {
    let form = TagForm::new("{version}_v{version}-ls{build}").unwrap();
    let by = |one: &str, two: &str| {
        let (one, two) = (tag(one), tag(two));
        (one.against_by(&two, &form), one.step_by(&two, &form))
    };
    let held = "5.3.2_v2.1.3-ls496";
    for (two, standing, step) in [
        (held, Standing::Same, Step::Same),
        ("v5.3.2.0_v2.1.3-ls0496", Standing::Same, Step::Same),
        ("6.0.0_v1.0.0-ls1", Standing::Earlier, Step::Major),
        ("5.4.0_v1.0.0-ls1", Standing::Earlier, Step::Minor),
        ("5.3.1_v3.0.0-ls999", Standing::Later, Step::Patch),
        // The second version and the build are no step of the first.
        ("5.3.2_v3.0.0-ls1", Standing::Earlier, Step::Build),
        ("5.3.2_v2.0.15-ls999", Standing::Later, Step::Build),
        ("5.3.2_v2.1.3-ls497", Standing::Earlier, Step::Build),
        ("5.3.2-ls497", Standing::Untellable, Step::Untellable),
    ] {
        assert_eq!(by(held, two), (standing, step), "{two}");
        assert_eq!(by(two, held), (standing.reversed(), step), "{two}");
    }
    // A number before the version is no step of it either.
    let form = TagForm::new("b{build}-{version}").unwrap();
    let step = |one: &str, two: &str| tag(one).step_by(&tag(two), &form);
    assert_eq!(step("b1-2.0", "b2-3.0"), Step::Build);
    assert_eq!(step("b1-2.0", "b1-3.0"), Step::Major);
    // A tag of no form at all is measured by its release.
    assert_eq!(step("2.0-r1", "2.1-r1"), Step::Minor);
}

#[test]
fn a_literal_prefix_makes_a_version_of_a_tag() {
    for (written, one, two) in [
        ("V{version}", "V3.1.4", "V3.1.10"),
        ("release-{version}", "release-0.15.2", "release-0.16.0"),
    ] {
        let form = TagForm::new(written).unwrap();
        assert_eq!(against(one, two), Standing::Untellable);
        assert_eq!(tag(one).against_by(&tag(two), &form), Standing::Earlier);
    }
}

#[test]
fn a_build_tag_is_ordered_by_the_release_it_carries() {
    assert_eq!(against("9.0.0", "4.0.20.3014-ls327"), Standing::Later);
    assert_eq!(against("4.0.14", "4.0.20.3014-ls327"), Standing::Earlier);
    assert_eq!(
        against("4.0.20.3014-ls327", "4.0.20.3014-ls327"),
        Standing::Same
    );
    assert_eq!(step("4.0.14", "4.0.20.3014-ls327"), Step::Patch);
}

#[test]
fn a_release_that_is_not_a_run_of_numbers_is_not_ordered_whatever_its_build() {
    assert_eq!(
        against("5.2.4_v2.0.15-ls479", "5.2.4_v2.0.15-ls480"),
        Standing::Untellable
    );
}

#[test]
fn a_lower_part_is_the_earlier_version() {
    assert_eq!(against("4.0.1", "4.0.2"), Standing::Earlier);
    assert_eq!(against("4.0.2", "4.0.1"), Standing::Later);
    assert_eq!(against("10.0.0", "9.9.9"), Standing::Later);
}

#[test]
fn a_leading_v_is_not_part_of_the_number_and_a_capital_one_is_no_version() {
    assert_eq!(against("v3.3.0", "3.3.0"), Standing::Same);
    assert_eq!(step("v3.3.0", "3.3.0"), Step::Same);
    assert_eq!(against("v3.4.0", "v3.3.0"), Standing::Later);
    assert_eq!(against("4.0.1", "V3.0.4"), Standing::Untellable);
    assert_eq!(step("4.0.1", "V3.0.4"), Step::Untellable);
    assert_eq!(tag("v").release(), None);
    assert_eq!(against("v", "4.0.1"), Standing::Untellable);
}

#[test]
fn a_shorter_tag_is_the_earlier_where_what_it_has_agrees() {
    assert_eq!(against("4.0", "4.0.1"), Standing::Earlier);
    assert_eq!(against("4.0.1", "4.0"), Standing::Later);
}

#[test]
fn a_tag_that_is_not_a_version_is_the_same_only_as_itself() {
    assert_eq!(against("latest", "4.0.1"), Standing::Untellable);
    assert_eq!(against("4.0.1", "nightly"), Standing::Untellable);
    assert_eq!(against("4.0.1-rc1", "4.0.1"), Standing::Untellable);
    assert_eq!(against("latest", "latest"), Standing::Same);
    assert_eq!(step("latest", "latest"), Step::Same);
    assert_eq!(step("release-0.14.5", "0.14.6"), Step::Untellable);
}

#[test]
fn the_part_that_moved_names_the_step() {
    assert_eq!(step("4.0.15", "5.0.0"), Step::Major);
    assert_eq!(step("v5.0.0", "4.0.15"), Step::Major);
    assert_eq!(step("4.0.15", "4.1.0"), Step::Minor);
    assert_eq!(step("4.0.15", "4.0.16"), Step::Patch);
    assert_eq!(step("4.0", "4.1"), Step::Minor);
    assert_eq!(step("4", "4.0.0"), Step::Same);
    assert_eq!(step("4.0.0.1", "4.0.0.2"), Step::Patch);
}

#[test]
fn a_tag_keeps_what_it_was_read_as() {
    let read = tag("v4.0.20-ls327");
    assert_eq!(read.as_str(), "v4.0.20-ls327");
    assert_eq!(read.to_string(), "v4.0.20-ls327");
    assert_eq!(read.release(), Some(&[4, 0, 20][..]));
    assert_eq!(read.suffix(), Some("ls327"));
    assert_eq!(tag("1.0-").suffix(), Some(""));
    assert_eq!(tag("1.0").suffix(), None);
    assert_eq!(tag("1..0").release(), None);
    assert_eq!(tag("1.0.").release(), None);
    assert_eq!(tag("99999999999999999999").release(), None);
    assert_eq!(tag("_x").release(), None);
}

#[test]
fn only_what_a_registry_takes_is_a_tag() {
    let refused = |text: &str| Tag::read(text, &Limits::default());
    assert_eq!(refused(""), Err(Error::Empty));
    assert_eq!(refused("-1"), Err(Error::Syntax { at: 0 }));
    assert_eq!(refused(".1"), Err(Error::Syntax { at: 0 }));
    assert_eq!(refused("1.0+build"), Err(Error::Syntax { at: 3 }));
    assert_eq!(refused("1.0 "), Err(Error::Syntax { at: 3 }));
    assert_eq!(refused("é"), Err(Error::Syntax { at: 0 }));
    let longest = "a".repeat(128);
    assert!(refused(&longest).is_ok());
    // The bound is public, as the grammar writes it.
    assert_eq!(crate::MOST_TAG_BYTES, longest.len());
    let longer = "a".repeat(129);
    assert_eq!(refused(&longer), Err(Error::Syntax { at: 128 }));
    assert_eq!(
        Tag::read("1.0.0", &Limits::default().length(4)),
        Err(Error::TooLong { limit: 4 })
    );
}

#[test]
fn equal_is_the_tag_as_written_and_against_is_order() {
    assert_ne!(tag("v1.0"), tag("1.0.0"));
    assert_eq!(against("v1.0", "1.0.0"), Standing::Same);
}
