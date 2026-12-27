use super::*;

fn direction(text: &str) -> Direction {
    text.parse::<Tag>().unwrap().direction()
}

#[test]
fn a_language_is_written_as_its_script_is() {
    for rtl in [
        "ar", "he-IL", "iw", "ug", "pa-PK", "az-Arab", "und-Hebr", "sd-PK", "fa", "dv", "nqo",
    ] {
        assert_eq!(direction(rtl), Direction::Rtl, "{rtl}");
    }
    for ltr in [
        "nl", "pa", "ar-Latn", "ug-KZ", "sd-IN", "en", "zh-Hant", "und",
    ] {
        assert_eq!(direction(ltr), Direction::Ltr, "{ltr}");
    }
}

#[test]
fn a_tag_without_a_language_is_written_as_its_region_likely_is() {
    assert_eq!(direction("und-IL"), Direction::Rtl);
    assert_eq!(direction("und-PK"), Direction::Rtl);
    assert_eq!(direction("und-NL"), Direction::Ltr);
}

#[test]
fn a_script_that_cannot_be_told_is_read_from_left_to_right() {
    // No likely subtags: the tag's own script says it, and without one
    // nothing does.
    assert_eq!(direction("qaa-Arab"), Direction::Rtl);
    assert_eq!(direction("qaa"), Direction::Ltr);
    assert_eq!(direction("x-ours"), Direction::Ltr);
    assert_eq!(direction("i-klingon"), Direction::Ltr);
}

#[test]
fn each_direction_has_its_name() {
    assert_eq!(Direction::Ltr.name(), "ltr");
    assert_eq!(Direction::Rtl.name(), "rtl");
    assert_eq!(Direction::ALL.map(Direction::name), ["ltr", "rtl"]);
}

#[test]
fn a_direction_is_found_by_its_name_alone() {
    for direction in Direction::ALL {
        assert_eq!(Direction::named(direction.name()), Some(direction));
    }
    for other in ["", "auto", "RTL", "right-to-left"] {
        assert_eq!(Direction::named(other), None, "{other}");
    }
}

#[test]
fn every_script_of_the_line_is_written_from_right_to_left() {
    for script in cldr::RTL_SCRIPTS_FOR_TESTS {
        assert!(cldr::is_rtl(script), "{script}");
    }
    assert!(!cldr::is_rtl("Latn"));
    assert!(!cldr::is_rtl("arab"));
}
