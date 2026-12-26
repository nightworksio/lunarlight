use super::*;

fn form(written: &str) -> BuildForm {
    BuildForm::new(written).unwrap()
}

#[test]
fn a_build_is_the_number_between_what_the_form_writes_around_it() {
    assert_eq!(form("ls{build}").build("ls123"), Some(123));
    assert_eq!(form("{build}-alpine").build("7-alpine"), Some(7));
    assert_eq!(form("r{build}.x").build("r07.x"), Some(7));
    assert_eq!(form("{build}").build("20260401"), Some(20_260_401));
    assert_eq!(
        form("{build}").build("18446744073709551615"),
        Some(u64::MAX)
    );
}

#[test]
fn a_suffix_that_is_not_of_the_form_names_no_build() {
    let ls = form("ls{build}");
    for suffix in [
        "",
        "ls",
        "123",
        "LS123",
        "r123",
        "ls12a",
        "ls1.2",
        "ls-1",
        "ls+1",
        "ls١",
        "xls123",
        "ls18446744073709551616",
    ] {
        assert_eq!(ls.build(suffix), None, "{suffix}");
    }
    assert_eq!(form("{build}-alpine").build("7"), None);
    // What the form writes before and after the number shares nothing.
    assert_eq!(form("a{build}a").build("a"), None);
}

#[test]
fn a_form_is_written_back_as_it_was_read() {
    for written in ["ls{build}", "{build}", "a_b.c-{build}-alpine3"] {
        assert_eq!(form(written).to_string(), written);
    }
}

#[test]
fn a_form_holds_its_number_once_and_only_what_a_tag_has() {
    for (written, error) in [
        ("", BuildFormError::NoBuild),
        ("ls", BuildFormError::NoBuild),
        ("ls{Build}", BuildFormError::NoBuild),
        ("ls{build", BuildFormError::NoBuild),
        ("{build}.{build}", BuildFormError::Repeated),
        ("l s{build}", BuildFormError::Syntax { at: 1 }),
        ("+{build}", BuildFormError::Syntax { at: 0 }),
        ("ls{build}-{n}", BuildFormError::Syntax { at: 10 }),
        ("é{build}", BuildFormError::Syntax { at: 0 }),
    ] {
        assert_eq!(BuildForm::new(written), Err(error), "{written}");
    }
}

#[test]
fn a_form_is_no_longer_than_a_tag() {
    let longest = format!("{}{BUILD}", "a".repeat(121));
    assert_eq!(longest.len(), MOST_TAG_BYTES);
    assert_eq!(form(&longest).to_string(), longest);
    assert_eq!(
        BuildForm::new(&format!("a{longest}")),
        Err(BuildFormError::TooLong { limit: 128 })
    );
}

#[test]
fn each_error_has_a_kind_and_a_message_without_the_text() {
    for (error, kind, message) in [
        (
            BuildFormError::TooLong { limit: 128 },
            "too_long",
            "the form of a build's suffix is longer than 128 bytes",
        ),
        (
            BuildFormError::NoBuild,
            "no_build",
            "the form of a build's suffix names no {build}",
        ),
        (
            BuildFormError::Repeated,
            "repeated",
            "the form of a build's suffix names {build} more than once",
        ),
        (
            BuildFormError::Syntax { at: 3 },
            "syntax",
            "the form of a build's suffix holds a character no tag has at byte 3",
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), message);
    }
}
