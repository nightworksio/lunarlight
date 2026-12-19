use super::*;

#[test]
fn what_starts_a_line_is_told_apart() {
    let mark =
        |rest: &str, notes| opener(rest.as_bytes(), notes).map(|(length, mark)| (mark, length));
    assert_eq!(mark(" x", false), Some((Mark::Space, 1)));
    assert_eq!(mark("\tx", false), Some((Mark::Space, 1)));
    assert_eq!(mark(">x", false), Some((Mark::Quote, 1)));
    assert_eq!(mark("- x", false), Some((Mark::Item, 1)));
    assert_eq!(mark("123) x", false), Some((Mark::Item, 4)));
    assert_eq!(mark("[^ab]: x", true), Some((Mark::Note, 6)));
    assert_eq!(mark("[^ab]: x", false), None);
    assert_eq!(mark("x", true), None);
    assert_eq!(mark("", true), None);
}

#[test]
#[cfg(feature = "parse")]
fn a_line_s_blocks_are_told_apart() {
    for (rest, opens) in [("#", true), ("###### a", true), ("#\tb", true)] {
        assert_eq!(atx(rest.as_bytes()), opens, "{rest:?}");
    }
    for rest in ["####### a", "#a", "", "a #"] {
        assert!(!atx(rest.as_bytes()), "{rest:?}");
    }
    for rest in ["***", "- - -", "___\t", "-- -  -"] {
        assert!(thematic(rest.as_bytes()), "{rest:?}");
    }
    for rest in ["**", "*-*", "a", "", "---a"] {
        assert!(!thematic(rest.as_bytes()), "{rest:?}");
    }
    assert!(blank(" \t") && blank("") && blank(b"  ".as_slice()));
    assert!(!blank(" a"));
    assert_eq!(closing("# a ##  "), Some(4..6));
    assert_eq!(closing("# #"), Some(2..3));
    assert_eq!(closing("#"), None);
    assert_eq!(closing("# a\\#"), None);
    assert_eq!(closing("# a#"), None);
    assert_eq!(closing("  ##"), None);
}
