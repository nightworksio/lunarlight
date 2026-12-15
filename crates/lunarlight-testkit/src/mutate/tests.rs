use std::cell::RefCell;
use std::collections::BTreeSet;

use super::*;
use crate::round_trip;

/// Lines of text, with characters of two, three and four bytes among them.
const TEXT: &str = "one\ntwo é\nthree € 😀\nfour\n\nsix, the last without a newline";

/// A text long enough for the longest repeat.
fn long() -> Vec<u8> {
    (0..40)
        .flat_map(|line| format!("line {line} of forty\n").into_bytes())
        .collect()
}

/// The copies of `input` that `mutator` makes in `rounds`, each with its one
/// edit, parsed by `parse` and checked by `holds`.
fn each_edit(
    mutator: &Mutator,
    input: &[u8],
    rounds: u64,
    mut holds: impl FnMut(&str, &[u8]),
) -> usize {
    let mut edited = 0_usize;
    for round in 0..rounds {
        let mutant = mutator.mutant(input, round);
        match mutant.edits() {
            [] => assert_eq!(mutant.bytes(), input, "no edit, no change"),
            [edit] => {
                holds(edit, mutant.bytes());
                edited = edited.saturating_add(1);
            }
            more => panic!("one edit was asked for, and there were {more:?}"),
        }
    }
    edited
}

/// The numbers in `phrase`, in their order.
fn numbers(phrase: &str) -> Vec<usize> {
    phrase
        .split(|character: char| !character.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().unwrap())
        .collect()
}

fn only(operation: Operation, seed: u64) -> Mutator {
    Mutator::new(seed).operations([operation]).edits(1)
}

fn joined(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

#[test]
fn one_seed_makes_the_same_copies_every_time() {
    let text = TEXT.as_bytes();
    let (one, again) = (Mutator::new(9), Mutator::new(9));
    for round in 0..200 {
        assert_eq!(one.mutant(text, round), again.mutant(text, round));
    }
    let rounds: BTreeSet<Vec<u8>> = (0..200)
        .map(|round| one.mutant(text, round).into_bytes())
        .collect();
    assert!(
        rounds.len() > 150,
        "rounds make other copies: {}",
        rounds.len()
    );
    let other = Mutator::new(10);
    let differ = (0..200)
        .filter(|round| one.mutant(text, *round) != other.mutant(text, *round))
        .count();
    assert!(differ > 150, "seeds make other copies: {differ}");
}

/// The copies of one seed, as they are on every host and in every version. A
/// change here changes the copy that a failure's seed and round name.
#[test]
fn a_seed_and_a_round_name_one_copy() {
    let mutator = Mutator::new(0x5eed).text();
    let copies: Vec<(String, Vec<String>)> = (0..4)
        .map(|round| {
            let mutant = mutator.mutant(TEXT.as_bytes(), round);
            let edits = mutant.edits().to_vec();
            (String::from_utf8_lossy(mutant.bytes()).into_owned(), edits)
        })
        .collect();
    assert_eq!(
        copies,
        PINNED.map(|(copy, edits)| (
            copy.to_owned(),
            edits.iter().map(|edit| (*edit).to_owned()).collect()
        ))
    );
}

const PINNED: [(&str, &[&str]); 4] = [
    ("", &["cut off at byte 0"]),
    (
        "one\ntwo é\n\\three € 😀\n\\three € 😀\nfour\n\nsix, the last wit a newline",
        &[
            "put in \"\\\\\" at byte 11",
            "deleted bytes 49..53",
            "repeated line 3",
        ],
    ),
    (
        "one\ntwo é\ntheix, the last without a newlinenewlinee €\n\ns",
        &[
            "repeated bytes 56..63",
            "deleted bytes 20..30",
            "deleted bytes 13..14",
            "swapped bytes 13..22 with 58..59",
        ],
    ),
    (
        "one\ntwo é\nthree € 😀\nfour\n\nsix, the last w\\ithout a newline",
        &["put in \"\\\\\" at byte 47"],
    ),
];

#[test]
fn a_delete_cuts_out_a_few_bytes() {
    let input = long();
    let mut longest = 0;
    let edited = each_edit(&only(Operation::Delete, 1), &input, 500, |edit, copy| {
        let [start, end] = numbers(edit)[..] else {
            panic!("{edit}")
        };
        assert_eq!(edit, format!("deleted bytes {start}..{end}"));
        assert!((1..=MOST_CUT).contains(&(end - start)), "{edit}");
        assert_eq!(copy, joined(&[&input[..start], &input[end..]]), "{edit}");
        longest = longest.max(end - start);
    });
    assert!(edited > 490, "a run from the very end is empty: {edited}");
    assert_eq!(longest, MOST_CUT);
    assert_eq!(
        only(Operation::Delete, 1).mutant(b"", 0).edits(),
        [] as [String; 0]
    );
}

#[test]
fn a_duplicate_repeats_a_few_bytes_after_themselves() {
    let input = long();
    let mut longest = 0;
    let edited = each_edit(
        &only(Operation::Duplicate, 2),
        &input,
        2000,
        |edit, copy| {
            let [start, end] = numbers(edit)[..] else {
                panic!("{edit}")
            };
            assert_eq!(edit, format!("repeated bytes {start}..{end}"));
            assert!((1..=MOST_REPEATED).contains(&(end - start)), "{edit}");
            let part = &input[start..end];
            assert_eq!(
                copy,
                joined(&[&input[..end], part, &input[end..]]),
                "{edit}"
            );
            longest = longest.max(end - start);
        },
    );
    assert!(edited > 1980, "a run from the very end is empty: {edited}");
    assert_eq!(longest, MOST_REPEATED);
}

#[test]
fn a_swap_exchanges_two_runs() {
    let input = long();
    let mut seen = BTreeSet::new();
    let edited = each_edit(&only(Operation::Swap, 3), &input, 1000, |edit, copy| {
        let [start, middle, other, end] = numbers(edit)[..] else {
            panic!("{edit}")
        };
        assert_eq!(
            edit,
            format!("swapped bytes {start}..{middle} with {other}..{end}")
        );
        assert!(start < middle && middle <= other && other < end, "{edit}");
        assert!(
            middle - start <= MOST_CUT && end - other <= MOST_CUT,
            "{edit}"
        );
        let expected = joined(&[
            &input[..start],
            &input[other..end],
            &input[middle..other],
            &input[start..middle],
            &input[end..],
        ]);
        assert_eq!(copy, expected, "{edit}");
        seen.insert((middle - start, end - other));
    });
    assert!(edited > 900, "a swap seldom finds no place: {edited}");
    assert!(seen.contains(&(MOST_CUT, MOST_CUT)) && seen.contains(&(1, 1)));
}

#[test]
fn a_truncate_cuts_off_the_end() {
    let input = TEXT.as_bytes();
    let mut places = BTreeSet::new();
    let edited = each_edit(&only(Operation::Truncate, 4), input, 400, |edit, copy| {
        let [at] = numbers(edit)[..] else {
            panic!("{edit}")
        };
        assert_eq!(edit, format!("cut off at byte {at}"));
        assert_eq!(copy, &input[..at]);
        places.insert(at);
    });
    assert!(edited < 400, "a cut at the end is no edit");
    assert!(places.contains(&0) && places.contains(&(input.len() - 1)));
}

#[test]
fn an_insert_puts_in_a_word_of_the_dictionary() {
    let input = TEXT.as_bytes();
    let mutator = only(Operation::Insert, 5).dictionary(["<<", "x"]);
    let mut words = BTreeSet::new();
    let mut places = BTreeSet::new();
    let edited = each_edit(&mutator, input, 300, |edit, copy| {
        let word = if edit.contains("\"<<\"") { "<<" } else { "x" };
        let [at] = numbers(edit)[..] else {
            panic!("{edit}")
        };
        assert_eq!(edit, format!("put in {word:?} at byte {at}"));
        assert_eq!(copy, joined(&[&input[..at], word.as_bytes(), &input[at..]]));
        words.insert(word);
        places.insert(at);
    });
    assert_eq!(edited, 300);
    assert_eq!(words.len(), 2);
    assert!(
        places.contains(&0) && places.contains(&input.len()),
        "at either end too"
    );
}

#[test]
fn the_signs_are_the_dictionary_unless_one_is_given() {
    let mutator = only(Operation::Insert, 6);
    let mut put = BTreeSet::new();
    each_edit(&mutator, b"", 2000, |_, copy| {
        put.insert(copy.to_vec());
    });
    let signs: BTreeSet<Vec<u8>> = SIGNS.iter().map(|sign| sign.as_bytes().to_vec()).collect();
    assert_eq!(put, signs);
    let none = mutator.dictionary([] as [&str; 0]);
    assert_eq!(
        each_edit(&none, b"abc", 50, |_, _| {}),
        0,
        "nothing to put in"
    );
}

#[test]
fn a_flip_flips_one_bit() {
    let input = TEXT.as_bytes();
    let mut bits = BTreeSet::new();
    let edited = each_edit(&only(Operation::Flip, 7), input, 400, |edit, copy| {
        let [bit, at] = numbers(edit)[..] else {
            panic!("{edit}")
        };
        assert_eq!(edit, format!("flipped bit {bit} of byte {at}"));
        let mut expected = input.to_vec();
        expected[at] ^= 1 << bit;
        assert_eq!(copy, expected);
        bits.insert(bit);
    });
    assert_eq!(edited, 400);
    assert_eq!(bits, (0..8).collect());
    assert_eq!(
        only(Operation::Flip, 7).mutant(b"", 0).edits(),
        [] as [String; 0]
    );
}

#[test]
fn a_line_is_cut_out_repeated_or_swapped() {
    let input = TEXT.as_bytes();
    let rows: Vec<&[u8]> = input.split_inclusive(|byte| *byte == b'\n').collect();
    let mut lines_seen = BTreeSet::new();
    each_edit(&only(Operation::DeleteLine, 8), input, 200, |edit, copy| {
        let [line] = numbers(edit)[..] else {
            panic!("{edit}")
        };
        assert_eq!(edit, format!("deleted line {line}"));
        let mut expected = rows.clone();
        expected.remove(line - 1);
        assert_eq!(copy, expected.concat());
        lines_seen.insert(line);
    });
    assert_eq!(lines_seen, (1..=rows.len()).collect());
    each_edit(
        &only(Operation::DuplicateLine, 9),
        input,
        200,
        |edit, copy| {
            let [line] = numbers(edit)[..] else {
                panic!("{edit}")
            };
            assert_eq!(edit, format!("repeated line {line}"));
            let mut expected = rows.clone();
            expected.insert(line, rows[line - 1]);
            assert_eq!(copy, expected.concat());
        },
    );
    let mut pairs = BTreeSet::new();
    let edited = each_edit(&only(Operation::SwapLines, 10), input, 400, |edit, copy| {
        let [first, second] = numbers(edit)[..] else {
            panic!("{edit}")
        };
        assert_eq!(edit, format!("swapped lines {first} and {second}"));
        assert!(first < second);
        let mut expected = rows.clone();
        expected.swap(first - 1, second - 1);
        assert_eq!(copy, expected.concat());
        pairs.insert((first, second));
    });
    assert_eq!(edited, 400);
    assert!(pairs.contains(&(1, 2)) && pairs.contains(&(1, rows.len())));
    assert!(pairs.contains(&(rows.len() - 1, rows.len())));
    for operation in [
        Operation::DeleteLine,
        Operation::DuplicateLine,
        Operation::SwapLines,
    ] {
        assert_eq!(
            only(operation, 11).mutant(b"", 0).edits(),
            [] as [String; 0]
        );
    }
    let one = only(Operation::SwapLines, 11).mutant(b"one line\n", 0);
    assert_eq!(
        one.edits(),
        [] as [String; 0],
        "one line has none to swap with"
    );
}

#[test]
fn a_copy_of_a_text_stays_a_text() {
    let input = TEXT.as_bytes();
    let mutator = Mutator::new(12)
        .text()
        .edits(8)
        .dictionary([b"\xff".as_slice(), "é".as_bytes()]);
    for round in 0..3000 {
        let mutant = mutator.mutant(input, round);
        assert!(
            std::str::from_utf8(mutant.bytes()).is_ok(),
            "round {round}: {:?}",
            mutant.edits()
        );
    }
    let mut bits = BTreeSet::new();
    each_edit(
        &only(Operation::Flip, 13).text(),
        "éa€".as_bytes(),
        300,
        |edit, copy| {
            let [bit, at] = numbers(edit)[..] else {
                panic!("{edit}")
            };
            assert_eq!(at, 2, "the one ASCII byte");
            assert_eq!(copy.len(), 6);
            bits.insert(bit);
        },
    );
    assert_eq!(bits, (0..7).collect());
    let none = only(Operation::Flip, 13).text().mutant("é".as_bytes(), 0);
    assert_eq!(none.edits(), [] as [String; 0], "no ASCII byte to flip");
    let mut cuts = BTreeSet::new();
    each_edit(
        &only(Operation::Truncate, 14).text(),
        "aé€😀".as_bytes(),
        200,
        |edit, _| {
            cuts.insert(numbers(edit)[0]);
        },
    );
    assert_eq!(cuts, BTreeSet::from([0, 1, 3, 6]));
}

#[test]
fn a_copy_has_at_least_one_edit_and_at_most_as_many_as_asked() {
    let counts = |mutator: &Mutator| -> BTreeSet<usize> {
        (0..300)
            .map(|round| mutator.mutant(b"abc", round).edits().len())
            .collect()
    };
    let inserts = Mutator::new(15).operations([Operation::Insert]);
    assert_eq!(counts(&inserts), BTreeSet::from([1, 2, 3, 4]));
    assert_eq!(counts(&inserts.clone().edits(2)), BTreeSet::from([1, 2]));
    assert_eq!(counts(&inserts.clone().edits(0)), BTreeSet::from([1]));
}

#[test]
fn no_operations_leaves_every_operation() {
    let all = Mutator::new(16);
    let none = Mutator::new(16).operations([]);
    for round in 0..100 {
        assert_eq!(
            all.mutant(TEXT.as_bytes(), round),
            none.mutant(TEXT.as_bytes(), round)
        );
    }
}

#[test]
fn a_copy_is_never_longer_than_the_longest() {
    let grow = Mutator::new(17)
        .operations([Operation::Duplicate])
        .edits(4)
        .longest(10);
    let mut cut = 0;
    for round in 0..200 {
        let mutant = grow.mutant(b"0123456789", round);
        assert!(mutant.bytes().len() <= 10);
        if let Some(last) = mutant.edits().last()
            && last.starts_with("cut off")
        {
            assert_eq!(last, "cut off at byte 10, the longest a copy is");
            cut += 1;
        }
    }
    assert!(cut > 100, "most copies grow too long: {cut}");
    let text = Mutator::new(18)
        .text()
        .operations([Operation::Insert])
        .dictionary(["x"])
        .edits(1)
        .longest(10);
    let mut places = BTreeSet::new();
    for round in 0..200 {
        let mutant = text.mutant("aaaaaaaaé".as_bytes(), round);
        assert!(std::str::from_utf8(mutant.bytes()).is_ok());
        assert!(mutant.bytes().len() <= 10);
        places.extend(mutant.edits().get(1).cloned());
    }
    assert_eq!(
        places,
        BTreeSet::from([9, 10].map(|at| format!("cut off at byte {at}, the longest a copy is"))),
        "the cut is before the é where the é would not fit whole"
    );
    let full = Mutator::new(19)
        .longest(3)
        .operations([Operation::Flip])
        .edits(1)
        .mutant(b"abc", 0);
    assert_eq!(
        full.edits().len(),
        1,
        "a copy as long as the longest is not cut"
    );
    let empty = Mutator::new(19)
        .longest(0)
        .operations([Operation::Insert])
        .dictionary(["<"])
        .edits(1);
    assert_eq!(
        empty.mutant(b"", 0).edits(),
        [
            r#"put in "<" at byte 0"#,
            "cut off at byte 0, the longest a copy is"
        ]
        .map(str::to_owned)
    );
}

#[test]
fn a_check_counts_what_it_tried() {
    let mutator = Mutator::new(20).rounds(10).longest(4);
    let tried = mutator
        .check(
            [
                ("short", b"abc".as_slice()),
                ("long", b"abcdef"),
                ("four", b"abcd"),
            ],
            |_| Ok(()),
        )
        .unwrap();
    assert_eq!(tried.inputs(), 2);
    assert_eq!(tried.mutants(), 20);
    assert_eq!(tried.skipped(), ["long"]);
    let none = mutator
        .clone()
        .rounds(0)
        .check([("short", b"abc".as_slice())], |_| Ok(()));
    assert_eq!(
        none.unwrap().mutants(),
        0,
        "no round is no copy, and no failure"
    );
}

#[test]
fn a_check_of_nothing_fails() {
    let mutator = Mutator::new(21).longest(2);
    assert_eq!(
        mutator.check([], |_| Ok(())).unwrap_err().to_string(),
        "there was nothing to copy: no input was given"
    );
    assert_eq!(
        mutator
            .check([("a", b"abc".as_slice()), ("b", b"abcd")], |_| Ok(()))
            .unwrap_err()
            .to_string(),
        "there was nothing to copy: every input is longer than 2 bytes: a, b"
    );
    assert_eq!(
        Mutator::new(21)
            .longest(1)
            .check([("a", b"ab".as_slice())], |_| Ok(()))
            .unwrap_err()
            .to_string(),
        "there was nothing to copy: every input is longer than 1 byte: a"
    );
}

#[test]
fn a_failure_names_the_copy_so_it_can_be_made_again() {
    let mutator = Mutator::new(22);
    let failed = RefCell::new(Vec::new());
    let failure = mutator
        .check([("text", TEXT.as_bytes())], |copy| {
            if copy.contains(&b'<') {
                failed.borrow_mut().push(copy.to_vec());
                return Err("a <".to_owned());
            }
            Ok(())
        })
        .unwrap_err();
    let [copy] = &failed.borrow()[..] else {
        panic!("one copy failed")
    };
    let round = (0..64)
        .find(|round| mutator.mutant(TEXT.as_bytes(), *round).bytes() == copy.as_slice())
        .unwrap();
    let again = mutator.mutant(TEXT.as_bytes(), round);
    assert!((0..round).all(|earlier| {
        !mutator
            .mutant(TEXT.as_bytes(), earlier)
            .bytes()
            .contains(&b'<')
    }));
    assert_eq!(
        failure.to_string(),
        format!(
            "a copy of `text`, seed 0x16, round {round}: a <\n  edits: {}\n  copy ({} bytes): {:?}\n  \
             made again by the same Mutator's `mutant(input, {round})`",
            again.edits().join("; "),
            copy.len(),
            String::from_utf8_lossy(copy)
        )
    );
    assert_eq!(format!("{failure:?}"), failure.to_string());
}

#[test]
fn a_failure_shows_the_start_of_a_long_copy() {
    let mutant = Mutant {
        bytes: vec![b'a'; SHOWN + 1],
        edits: vec!["one".to_owned(), "two".to_owned()],
    };
    let failure = Failure::of(1, "long", 2, &mutant, "why").to_string();
    assert_eq!(
        failure,
        format!(
            "a copy of `long`, seed 0x1, round 2: why\n  edits: one; two\n  copy ({} bytes): \"{}\"…\n  \
             made again by the same Mutator's `mutant(input, 2)`",
            SHOWN + 1,
            "a".repeat(SHOWN)
        )
    );
    let fits = Mutant {
        bytes: vec![b'a'; SHOWN],
        edits: vec![],
    };
    assert!(
        !Failure::of(1, "fits", 2, &fits, "why")
            .to_string()
            .contains('…')
    );
    let one = Mutant {
        bytes: vec![b'a'],
        edits: vec![],
    };
    assert!(
        Failure::of(1, "one", 2, &one, "why")
            .to_string()
            .contains("copy (1 byte): \"a\"\n"),
        "{}",
        Failure::of(1, "one", 2, &one, "why")
    );
}

#[test]
fn a_property_that_panics_fails() {
    let failure = Mutator::new(23)
        .rounds(1)
        .check([("a", b"a".as_slice())], |_| panic!("it broke"))
        .unwrap_err();
    assert!(
        failure
            .to_string()
            .starts_with("a copy of `a`, seed 0x17, round 0: the property panicked: it broke\n"),
        "{failure}"
    );
}

#[test]
fn a_format_that_gives_back_what_it_reads_round_trips() {
    let lines = round_trip(
        |bytes: &[u8]| String::from_utf8(bytes.to_vec()),
        |text: &String| Ok(text.clone().into_bytes()),
    );
    let tried = Mutator::new(24)
        .rounds(500)
        .check(
            [("text", TEXT.as_bytes()), ("long", &long())],
            round_trips(&lines),
        )
        .unwrap();
    assert_eq!(tried.mutants(), 1000);
}

#[test]
fn a_format_that_loses_a_byte_is_found_out() {
    let lossy = round_trip(
        |bytes: &[u8]| String::from_utf8(bytes.to_vec()),
        |text: &String| Ok(text.replace('\r', "").into_bytes()),
    );
    let failure = Mutator::new(25)
        .text()
        .dictionary(["\r", "a"])
        .check([("text", TEXT.as_bytes())], round_trips(&lossy))
        .unwrap_err()
        .to_string();
    assert!(
        failure.contains(": it was read, and written otherwise, at line "),
        "{failure}"
    );
    assert!(failure.contains("\\r"), "{failure}");
    let fragile = round_trip(
        |bytes: &[u8]| {
            assert!(!bytes.contains(&0), "a NUL");
            Ok::<_, String>(bytes.to_vec())
        },
        |bytes: &Vec<u8>| Ok(bytes.clone()),
    );
    let failure = Mutator::new(26)
        .operations([Operation::Insert])
        .dictionary(["\0"])
        .check([("text", TEXT.as_bytes())], round_trips(&fragile))
        .unwrap_err()
        .to_string();
    assert!(
        failure.starts_with("a copy of `text`, seed 0x1a, round 0: the reader panicked: a NUL\n"),
        "{failure}"
    );
}
