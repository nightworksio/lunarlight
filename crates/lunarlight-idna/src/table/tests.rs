use super::*;

#[test]
fn every_line_of_the_file_is_read() {
    let tables = Tables::get();
    assert!(tables.pvalid.contains('a') && tables.pvalid.contains('\u{e9}'));
    assert!(!tables.pvalid.contains('A') && !tables.pvalid.contains('\u{b7}'));
    assert!(tables.marks.contains('\u{301}') && !tables.marks.contains('a'));
    assert_eq!(tables.bidi.len(), 13);
    assert_eq!(tables.joining.len(), JOINING.len());
    assert_eq!(tables.scripts.len(), 5);
    assert_eq!(tables.bidi('a'), Bidi::L);
    assert_eq!(tables.bidi('\u{5d0}'), Bidi::R);
    assert_eq!(tables.bidi('\u{628}'), Bidi::Al);
    assert_eq!(tables.bidi('\u{660}'), Bidi::An);
    assert_eq!(tables.bidi('1'), Bidi::En);
    assert_eq!(tables.bidi('-'), Bidi::Es);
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
    assert_eq!(tables.class('\u{94d}'), 9);
    assert_eq!(tables.class('\u{301}'), 230);
    assert_eq!(tables.class('a'), 0);
    assert_eq!(tables.composed.get(&('a', '\u{301}')), Some(&'\u{e1}'));
    assert_eq!(tables.decomposed.get(&'\u{e1}'), Some(&('a', '\u{301}')));
}

#[test]
fn a_word_that_is_no_run_is_left_out() {
    let set = Set::read(["x", "10-y", "20", "30-31"].into_iter());
    assert_eq!(set.0, [(0x20, 0x20), (0x30, 0x31)]);
    assert!(set.contains('\u{31}') && !set.contains('\u{32}') && !set.contains('\u{1f}'));
    let tables =
        Tables::read("bidi XX 1\njoining Q 1\nccc x 1\ncompose 61+300 x=1=2 61+301=e1\nother 1");
    assert!(tables.bidi.is_empty() && tables.joining.is_empty() && tables.classes.is_empty());
    assert_eq!(tables.composed.len(), 1);
}

#[test]
fn the_mapping_says_what_becomes_of_each_character() {
    let mapping = Mapping::get();
    assert_eq!(mapping.status('a'), Status::Valid);
    assert_eq!(mapping.status('-'), Status::Valid);
    assert_eq!(mapping.status(' '), Status::Valid);
    assert_eq!(mapping.status('A'), Status::Mapped(&['a']));
    assert_eq!(mapping.status('\u{3002}'), Status::Mapped(&['.']));
    assert_eq!(mapping.status('\u{fb00}'), Status::Mapped(&['f', 'f']));
    assert_eq!(mapping.status('\u{ad}'), Status::Ignored);
    assert_eq!(mapping.status('\u{df}'), Status::Deviation(&['s', 's']));
    assert_eq!(mapping.status('\u{200d}'), Status::Deviation(&[]));
    assert_eq!(mapping.status('\u{fffd}'), Status::Disallowed);
    assert_eq!(mapping.status('\u{10ffff}'), Status::Disallowed);
}

#[test]
fn a_mapping_word_that_is_no_run_is_left_out() {
    let mapping = Mapping::read("valid 61\nmapped x=61 41 42=61 43-44=61+62 45=zz\nother 1");
    assert_eq!(mapping.mapped.len(), 3);
    assert_eq!(mapping.status('C'), Status::Mapped(&['a', 'b']));
    assert_eq!(mapping.status('D'), Status::Mapped(&['a', 'b']));
    assert_eq!(mapping.status('E'), Status::Mapped(&[]));
    assert_eq!(mapping.status('F'), Status::Disallowed);
    assert_eq!(mapping.status('@'), Status::Disallowed);
}
