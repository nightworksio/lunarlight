use super::*;
use crate::testing::{edges, runs, within};

/// The scripts the file has a line for.
const SCRIPTS: [&str; 5] = ["Greek", "Hebrew", "Hiragana", "Katakana", "Han"];

#[test]
fn every_line_of_the_file_is_read() {
    let tables = Tables::get();
    assert!(tables.is_pvalid('a') && tables.is_pvalid('\u{e9}'));
    assert!(!tables.is_pvalid('A') && !tables.is_pvalid('\u{b7}'));
    assert!(tables.is_mark('\u{301}') && !tables.is_mark('a'));
    assert_eq!(tables.bidi.len(), 13);
    assert_eq!(tables.joining.len(), JOINING.len());
    assert_eq!(tables.scripts.len(), SCRIPTS.len());
    assert_eq!(tables.classes.len(), 54);
    assert_eq!(tables.bidi('a'), Bidi::L);
    assert_eq!(tables.bidi('\u{5d0}'), Bidi::R);
    assert_eq!(tables.bidi('\u{628}'), Bidi::Al);
    assert_eq!(tables.bidi('\u{660}'), Bidi::An);
    assert_eq!(tables.bidi('1'), Bidi::En);
    assert_eq!(tables.bidi('-'), Bidi::Es);
    assert_eq!(tables.bidi(','), Bidi::Cs);
    assert_eq!(tables.bidi('$'), Bidi::Et);
    assert_eq!(tables.bidi('\u{200c}'), Bidi::Bn);
    assert_eq!(tables.bidi('\u{300}'), Bidi::Nsm);
    assert_eq!(tables.bidi('\u{b7}'), Bidi::On);
    // What UTS #46 takes and IDNA2008 does not is read too: a space, a
    // tab, a line feed and a symbol.
    assert_eq!(tables.bidi(' '), Bidi::Other);
    assert_eq!(tables.bidi('\t'), Bidi::Other);
    assert_eq!(tables.bidi('\n'), Bidi::Other);
    assert_eq!(tables.bidi('!'), Bidi::On);
    assert_eq!(tables.joining('\u{628}'), Joining::Dual);
    assert_eq!(tables.joining('\u{627}'), Joining::Right);
    assert_eq!(tables.joining('\u{a872}'), Joining::Left);
    assert_eq!(tables.joining('\u{64b}'), Joining::Transparent);
    assert_eq!(tables.joining('a'), Joining::None);
    // THIN YEH, which Unicode 14 added, and PEPET, a mark Unicode 16 added
    // and ArabicShaping.txt leaves to its general category.
    assert_eq!(tables.joining('\u{886}'), Joining::Dual);
    assert_eq!(tables.joining('\u{897}'), Joining::Transparent);
    assert!(tables.script('\u{3b1}', "Greek") && !tables.script('a', "Greek"));
    assert!(tables.script('\u{4e08}', "Han") && !tables.script('\u{4e08}', "Hebrew"));
    assert!(tables.script('\u{5d0}', "Hebrew") && !tables.script('\u{5d0}', "Han"));
    assert!(tables.script('\u{3042}', "Hiragana") && tables.script('\u{30a2}', "Katakana"));
    assert!(!tables.script('\u{3b1}', "") && !tables.script('\u{3b1}', "Latin"));
    assert_eq!(tables.class('\u{94d}'), 9);
    assert_eq!(tables.class('\u{301}'), 230);
    assert_eq!(tables.class('a'), 0);
    assert_eq!(tables.composed('a', '\u{301}'), Some('\u{e1}'));
    assert_eq!(tables.composed('\u{301}', 'a'), None);
    assert_eq!(tables.composed('a', 'a'), None);
    assert_eq!(tables.decomposed('\u{e1}'), Some(('a', '\u{301}')));
    assert_eq!(tables.decomposed('a'), None);
}

#[test]
fn a_word_that_is_no_run_is_left_out() {
    let tables =
        Tables::read("bidi XX 1\njoining Q 1\nccc x 1\ncompose 61+300 x=1=2 61+301=e1\nother 1");
    assert!(tables.bidi.is_empty() && tables.joining.is_empty() && tables.classes.is_empty());
    assert_eq!(tables.composed.len(), 1);
    assert_eq!(tables.decomposed.len(), 1);
    assert_eq!(tables.composed('a', '\u{301}'), Some('\u{e1}'));
    assert!(!tables.is_pvalid('\u{1}') && !tables.is_mark('\u{1}'));
}

#[test]
fn a_composition_is_two_characters_and_what_they_make() {
    assert_eq!(composition("61+301=e1"), Some(('a', '\u{301}', '\u{e1}')));
    for word in [
        "61+301",
        "61=e1",
        "61+301=",
        "+301=e1",
        "61+=e1",
        "d800+301=e1",
        "x+301=e1",
    ] {
        assert_eq!(composition(word), None, "{word}");
    }
}

#[test]
fn the_first_and_the_last_run_of_a_set_end_where_the_file_says() {
    let tables = Tables::get();
    for (character, held) in [
        ('\u{2c}', false),
        ('\u{2d}', true),
        ('\u{2e}', false),
        ('\u{2f}', false),
        ('\u{30}', true),
        ('\u{39}', true),
        ('\u{3a}', false),
        ('\u{3134f}', false),
        ('\u{31350}', true),
        ('\u{33479}', true),
        ('\u{3347a}', false),
        (char::MAX, false),
    ] {
        assert_eq!(tables.is_pvalid(character), held, "{character:?}");
    }
    // U+0340 is a mark no label may hold, and so none here.
    for (character, held) in [
        ('\u{2ff}', false),
        ('\u{300}', true),
        ('\u{33f}', true),
        ('\u{340}', false),
        ('\u{1e943}', false),
        ('\u{1e944}', true),
        ('\u{1e94a}', true),
        ('\u{1e94b}', false),
    ] {
        assert_eq!(tables.is_mark(character), held, "{character:?}");
        assert!(!held || crate::is_mark(character), "{character:?}");
    }
    assert!(crate::is_mark('\u{340}'));
}

#[test]
fn every_run_of_a_set_ends_where_it_is_written() {
    let tables = Tables::get();
    let pvalid = runs(WRITTEN, "pvalid ");
    assert_eq!(pvalid.len(), 1237);
    for character in edges(&pvalid) {
        assert_eq!(
            tables.is_pvalid(character),
            within(&pvalid, character),
            "{character:?}"
        );
    }
    let marks = runs(WRITTEN, "mark ");
    assert_eq!(marks.len(), 335);
    for character in edges(&marks) {
        assert_eq!(
            tables.is_mark(character),
            within(&marks, character),
            "{character:?}"
        );
        // A mark a label may hold is a mark.
        assert!(
            !within(&marks, character) || crate::is_mark(character),
            "{character:?}"
        );
    }
}

#[test]
fn every_run_of_a_bidi_class_ends_where_it_is_written() {
    let tables = Tables::get();
    let lines: Vec<(Bidi, Vec<(u32, u32)>)> = BIDI
        .iter()
        .map(|(name, class)| (*class, runs(WRITTEN, &format!("bidi {name} "))))
        .collect();
    let written = lines.iter().filter(|(_, written)| !written.is_empty());
    assert_eq!(written.count(), 13);
    for (_, written) in &lines {
        for character in edges(written) {
            let said = lines
                .iter()
                .find(|(_, written)| within(written, character))
                .map_or(Bidi::L, |(class, _)| *class);
            assert_eq!(tables.bidi(character), said, "{character:?}");
        }
    }
}

#[test]
fn every_run_of_a_joining_type_ends_where_it_is_written() {
    let tables = Tables::get();
    for (name, kind) in JOINING {
        let written = runs(WRITTEN, &format!("joining {name} "));
        assert!(!written.is_empty(), "{name}");
        for character in edges(&written) {
            let joins = tables.joining(character) == kind;
            assert_eq!(joins, within(&written, character), "{name} {character:?}");
        }
    }
}

#[test]
fn every_run_of_a_script_ends_where_it_is_written() {
    let tables = Tables::get();
    for name in SCRIPTS {
        let written = runs(WRITTEN, &format!("script {name} "));
        assert!(!written.is_empty(), "{name}");
        for character in edges(&written) {
            let held = within(&written, character);
            assert_eq!(tables.script(character, name), held, "{name} {character:?}");
        }
    }
}

#[test]
fn every_run_of_a_combining_class_ends_where_it_is_written() {
    let tables = Tables::get();
    let lines: Vec<&str> = WRITTEN
        .lines()
        .filter_map(|line| line.strip_prefix("ccc "))
        .collect();
    assert_eq!(lines.len(), 54);
    for line in lines {
        let (name, _) = line.split_once(' ').unwrap();
        let class: u8 = name.parse().unwrap();
        let written = runs(WRITTEN, &format!("ccc {name} "));
        for character in edges(&written) {
            let of_it = tables.class(character) == class;
            assert_eq!(of_it, within(&written, character), "{name} {character:?}");
        }
    }
}

#[test]
fn every_composition_of_the_file_is_read_both_ways() {
    let tables = Tables::get();
    let line = WRITTEN
        .lines()
        .find_map(|line| line.strip_prefix("compose "));
    let words: Vec<&str> = line.unwrap().split(' ').collect();
    assert_eq!(words.len(), 942);
    for word in words {
        let (first, second, composite) = composition(word).unwrap();
        assert_eq!(tables.composed(first, second), Some(composite), "{word}");
        assert_eq!(
            tables.decomposed(composite),
            Some((first, second)),
            "{word}"
        );
    }
    assert_eq!(tables.composed.len(), 942);
    assert_eq!(tables.decomposed.len(), 942);
}
