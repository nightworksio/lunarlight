use super::*;

fn form(written: &str) -> TagForm {
    TagForm::new(written).unwrap()
}

#[test]
fn a_tag_of_a_form_is_its_numbers_from_the_left() {
    for (written, tag, held) in [
        ("V{version}", "V3.1.4", vec![vec![3, 1, 4]]),
        ("release-{version}", "release-0.15.2", vec![vec![0, 15, 2]]),
        (
            "{version}_v{version}-ls{build}",
            "5.3.2_v2.1.3-ls496",
            vec![vec![5, 3, 2], vec![2, 1, 3], vec![496]],
        ),
        (
            "{version}-r{build}-ls{build}",
            "4.1.5-r0-ls377",
            vec![vec![4, 1, 5], vec![0], vec![377]],
        ),
        ("{build}.{version}", "1.2.3", vec![vec![1], vec![2, 3]]),
        ("b{version}", "b4567", vec![vec![4567]]),
        ("{version}", "18446744073709551615", vec![vec![u64::MAX]]),
        // A `v` before a number a tag starts with, and the form's own.
        ("{version}-ls{build}", "v4-ls1", vec![vec![4], vec![1]]),
        ("{build}-{version}", "v4-1", vec![vec![4], vec![1]]),
        ("v{version}", "v4", vec![vec![4]]),
    ] {
        assert_eq!(form(written).numbers(tag), Some(held), "{written} {tag}");
    }
}

#[test]
fn a_tag_that_is_not_of_the_form_holds_no_numbers() {
    for (written, tags) in [
        (
            "{version}-ls{build}",
            &[
                "",
                "4",
                "4-ls",
                "-ls1",
                "4-LS1",
                "4-r1",
                "4-ls1a",
                "4-ls1.2",
                "4.-ls1",
                ".4-ls1",
                "4..1-ls1",
                "vv4-ls1",
                "V4-ls1",
                "x4-ls1",
                "4-ls\u{661}",
                "4-ls18446744073709551616",
                "18446744073709551616-ls1",
            ][..],
        ),
        ("v{version}", &["4", "vv4", "V4"][..]),
        (
            "{build}-{version}-alpine",
            &["7-1", "7.1-1-alpine", "7-1-alpine3"][..],
        ),
        // What the form writes before and after the number shares nothing.
        ("a{version}a", &["a", "aa"][..]),
    ] {
        for tag in tags {
            assert_eq!(form(written).numbers(tag), None, "{written} {tag}");
        }
    }
}

#[test]
fn a_form_is_written_back_as_it_was_read() {
    for written in [
        "{version}-ls{build}",
        "{version}",
        "a_b.c-{version}-alpine3",
    ] {
        assert_eq!(form(written).to_string(), written);
        assert_eq!(form(written).as_str(), written);
    }
}

#[test]
fn a_form_holds_a_version_and_only_what_a_tag_has() {
    for (written, error) in [
        ("", TagFormError::NoVersion),
        ("ls", TagFormError::NoVersion),
        // The form of a suffix is that of no whole tag.
        ("ls{build}", TagFormError::NoVersion),
        ("{build}-r{build}", TagFormError::NoVersion),
        ("ls{Build}", TagFormError::Syntax { at: 2 }),
        ("ls{build", TagFormError::Syntax { at: 2 }),
        ("l s{build}", TagFormError::Syntax { at: 1 }),
        ("+{build}", TagFormError::Syntax { at: 0 }),
        ("ls{build}-{n}", TagFormError::Syntax { at: 10 }),
        ("\u{e9}{build}", TagFormError::Syntax { at: 0 }),
        // The first that is wrong, from the start.
        ("{build}{build}+", TagFormError::Ambiguous { at: 7 }),
        ("+{build}{build}", TagFormError::Syntax { at: 0 }),
    ] {
        assert_eq!(TagForm::new(written), Err(error), "{written}");
    }
}

#[test]
fn a_form_says_where_each_number_ends() {
    for (written, at) in [
        ("{version}{build}", 9),
        ("{version}{version}", 9),
        ("{build}{version}", 7),
        ("1{build}", 1),
        ("a1{version}", 2),
        ("{build}0", 7),
        ("{version}0", 9),
        ("{version}.{build}", 9),
    ] {
        let refused = TagForm::new(written).unwrap_err();
        assert_eq!(refused, TagFormError::Ambiguous { at }, "{written}");
    }
    for written in ["1.{version}", "{build}.{version}", "{version}a0.{build}"] {
        assert_eq!(form(written).as_str(), written);
    }
}

#[test]
fn a_form_is_no_longer_than_a_tag() {
    let longest = format!("{}{VERSION}", "a".repeat(119));
    assert_eq!(longest.len(), MOST_TAG_BYTES);
    assert_eq!(form(&longest).as_str(), longest);
    assert_eq!(
        TagForm::new(&format!("a{longest}")),
        Err(TagFormError::TooLong { limit: 128 })
    );
}

#[test]
fn each_error_has_a_kind_and_a_message_without_the_text() {
    for (error, kind, message) in [
        (
            TagFormError::TooLong { limit: 128 },
            "too_long",
            "the form of a tag is longer than 128 bytes",
        ),
        (
            TagFormError::NoVersion,
            "no_version",
            "the form of a tag names no {version}",
        ),
        (
            TagFormError::Ambiguous { at: 9 },
            "ambiguous",
            "the form of a tag does not say where a number ends at byte 9",
        ),
        (
            TagFormError::Syntax { at: 3 },
            "syntax",
            "the form of a tag holds a character no tag has at byte 3",
        ),
    ] {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), message);
    }
}
