use super::*;
use crate::marker::{LEAD, ascii, check, end, start};

/// The names `text` holds, each with what it is around and whether its end
/// is there.
fn names(text: &str) -> Vec<(String, String, bool)> {
    let reading = read(text);
    let marks = reading.marks().iter();
    marks
        .map(|mark| {
            let said = reading.plain()[mark.plain()].to_owned();
            (mark.name().to_owned(), said, mark.is_whole())
        })
        .collect()
}

#[test]
fn a_check_is_the_crc_openpgp_publishes() {
    // The check value of CRC-24/OPENPGP is 0x21CF02.
    assert_eq!(check("123456789"), "Ic8C");
    assert_eq!(check(""), "twTO");
}

#[test]
fn a_marker_is_the_joiner_and_the_twins_of_ascii() {
    let signs = |marker: &str| -> String {
        let (lead, tags) = marker.split_at(LEAD.len_utf8());
        assert_eq!(lead, "\u{200C}");
        tags.chars().map(|tag| ascii(tag).unwrap()).collect()
    };
    let checked = check("a b|é");
    assert_eq!(signs(&start("a b|é")), format!("(a%20b%7C%C3%A9{checked}|"));
    assert_eq!(signs(&end("a b|é")), format!("){checked}|"));
    for other in ['a', '\u{E0001}', '\u{E001F}', '\u{E0080}', '\u{E0100}'] {
        assert_eq!(ascii(other), None, "{other:?}");
    }
    assert_eq!(ascii('\u{E0020}'), Some(' '));
    assert_eq!(ascii('\u{E007F}'), Some('\u{7F}'));
}

#[test]
fn a_marked_text_is_longer_by_what_is_said_of_it() {
    for name in ["a", "auth.failed", "n-1_2"] {
        let (text, long) = ("Hello", name.len());
        let marked = mark(text, name).unwrap();
        let units = marked.encode_utf16().count() - text.encode_utf16().count();
        assert_eq!(units, 2 * long + 26, "{name}");
        assert_eq!(marked.len() - text.len(), 4 * long + 54, "{name}");
    }
}

#[test]
fn a_text_cut_anywhere_is_read_as_no_other_name() {
    let inner = mark("Ana", "who").unwrap();
    let text = mark(&format!("Hello {inner}!"), "auth.hello").unwrap();
    let places: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    for &from in &places {
        for &to in places.iter().filter(|to| **to >= from) {
            let reading = read(&text[from..to]);
            let known = |name: &str| matches!(name, "auth.hello" | "who");
            assert!(reading.marks().iter().all(|mark| known(mark.name())));
            // Nothing of a marker is left in the plain text, but for the
            // joiner that a cut left alone at the end.
            let plain = reading.plain().trim_end_matches(LEAD);
            assert!("Hello Ana!".contains(plain), "{from}..{to}: {plain:?}");
        }
    }
}

#[test]
fn a_marker_that_lost_or_changed_a_character_names_nothing() {
    let marker = start("auth.hello");
    let signs: Vec<char> = marker.chars().collect();
    for at in 1..signs.len() {
        let mut lost = signs.clone();
        lost.remove(at);
        let mut changed = signs.clone();
        changed[at] = if signs[at] == '\u{E0061}' {
            '\u{E0062}'
        } else {
            '\u{E0061}'
        };
        for broken in [lost, changed] {
            let text: String = broken.into_iter().collect();
            let reading = read(&text);
            assert_eq!(reading.marks(), [], "{at}");
            assert_eq!(reading.faults().len(), 1, "{at}");
            assert_eq!(reading.plain(), "", "{at}");
        }
    }
}

#[test]
fn a_name_within_another_and_across_it_is_told_by_its_check() {
    let whole = |name: &str, said: &str| (name.to_owned(), said.to_owned(), true);
    let (x, y) = (start("x"), start("y"));
    let (past_x, past_y) = (end("x"), end("y"));
    let nested = format!("{x}a{y}b{past_y}c{past_x}");
    assert_eq!(names(&nested), [whole("x", "abc"), whole("y", "b")]);
    let crossed = format!("{x}a{y}b{past_x}c{past_y}");
    assert_eq!(names(&crossed), [whole("x", "ab"), whole("y", "bc")]);
    let same = format!("{x}a{x}b{past_x}c{past_x}");
    assert_eq!(names(&same), [whole("x", "abc"), whole("x", "b")]);
}

#[test]
fn a_text_of_many_markers_is_read_in_one_pass() {
    // As many starts with no end, and as many ends, as a page of a megabyte
    // holds: a search from each for its own would not come back.
    let many = 20_000;
    let starts: String = (0..many).map(|at| start(&at.to_string())).collect();
    let ends: String = (0..many).map(|at| end(&at.to_string())).collect();
    let reading = read(&format!("{starts}a{ends}"));
    assert_eq!(reading.marks().len(), many);
    assert!(reading.marks().iter().all(Mark::is_whole));
    assert_eq!((reading.plain(), reading.faults()), ("a", [].as_slice()));
}

#[test]
fn an_error_says_what_is_wrong() {
    let said = [
        (
            Error::NoName,
            "no_name",
            "a text is marked with a name, and this one is empty",
        ),
        (
            Error::NameTooLong,
            "name_too_long",
            "a name is 4096 bytes at most",
        ),
        (
            Error::PartOutOfPlace,
            "part_out_of_place",
            "the parts to mark are in order, within the text and between its characters",
        ),
    ];
    for (error, kind, words) in said {
        assert_eq!((error.kind(), error.to_string().as_str()), (kind, words));
    }
    let names = FaultKind::ALL.map(FaultKind::name);
    assert_eq!(names, ["cut", "changed", "unstarted"]);
}
