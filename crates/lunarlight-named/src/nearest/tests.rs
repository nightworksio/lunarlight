use super::{Budget, edits, nearest, within};
use lunarlight_testkit::{Seeded, every_text};

fn near<'k>(name: &str, known: &[&'k str]) -> Option<&'k str> {
    nearest(name, known.iter().copied(), Budget::STANDARD)
}

#[test]
fn the_distance_counts_insertions_removals_and_replacements() {
    assert_eq!(edits("kitten", "sitting"), 3);
    assert_eq!(edits("", "abc"), 3);
    assert_eq!(edits("abc", ""), 3);
    assert_eq!(edits("", ""), 0);
    assert_eq!(edits("flaw", "lawn"), 2);
    assert_eq!(edits("same", "same"), 0);
    assert_eq!(edits("a", "A"), 1);
}

#[test]
fn the_distance_counts_characters_and_not_bytes() {
    assert_eq!(edits("é", "e"), 1);
    assert_eq!(edits("ééé", ""), 3);
    assert_eq!(edits("naïve", "naive"), 1);
    assert_eq!(edits("🦀", "🐘"), 1);
}

/// The distance as its definition gives it: the fewest of a replacement,
/// a removal and an insertion at the first character, tried every way.
fn plain(one: &[char], other: &[char]) -> usize {
    match (one.split_first(), other.split_first()) {
        (None, _) => other.len(),
        (_, None) => one.len(),
        (Some((left, one_rest)), Some((right, other_rest))) => {
            let replaced = plain(one_rest, other_rest).saturating_add(usize::from(left != right));
            let removed = plain(one_rest, other).saturating_add(1);
            let inserted = plain(one, other_rest).saturating_add(1);
            replaced.min(removed).min(inserted)
        }
    }
}

/// Every text of up to `longest` letters of `a`, `b` and `c`.
fn texts(longest: usize) -> Vec<Vec<char>> {
    let all = every_text(&["a", "b", "c"], longest);
    all.iter().map(|text| text.chars().collect()).collect()
}

#[test]
fn a_count_stopped_at_a_bound_answers_as_the_definition_does() {
    let all = texts(3);
    for one in &all {
        for other in &all {
            let whole = plain(one, other);
            for most in 0..=4 {
                assert_eq!(
                    within(one, other, most),
                    (whole <= most).then_some(whole),
                    "{one:?} {other:?} within {most}"
                );
            }
        }
    }
}

#[test]
fn the_distance_is_symmetric_and_bounded() {
    let all = texts(3);
    for one in &all {
        for other in &all {
            let (left, right): (String, String) = (one.iter().collect(), other.iter().collect());
            assert_eq!(edits(&left, &right), edits(&right, &left));
            assert!(edits(&left, &right) <= one.len().max(other.len()));
        }
    }
}

#[test]
fn suggests_the_known_name_a_misspelt_one_most_likely_meant() {
    let cases: [(&str, &str, &[&str]); 7] = [
        ("newcode", "newCode", &["uncovered", "newCode", "trees"]),
        ("tress", "trees", &["runner", "trees"]),
        ("co", "ci", &["trees", "ci"]),
        ("abcxyf", "abcdef", &["abcdef"]),
        (
            "prePshBdgt",
            "prePushBudget",
            &["watchBudget", "prePushBudget"],
        ),
        ("max", "may", &["may", "mix"]),
        ("abcdef", "abcdxf", &["abxyef", "abcdxf"]),
    ];
    for (name, meant, known) in cases {
        assert_eq!(near(name, known), Some(meant), "{name:?}");
    }
}

#[test]
fn suggests_nothing_when_no_known_name_is_close() {
    let cases: [(&str, &[&str]); 4] = [
        ("abc", &["ci"]),
        ("abcde", &["abxye"]),
        ("preBudgetPushed", &["prePushBudget"]),
        ("workers", &[]),
    ];
    for (name, known) in cases {
        assert_eq!(near(name, known), None, "{name:?}");
    }
}

#[test]
fn the_first_of_equally_near_names_is_the_one_whatever_comes_after() {
    assert_eq!(near("max", &["mix", "may"]), Some("mix"));
    assert_eq!(near("cat", &["bat", "cut", "car"]), Some("bat"));
    assert_eq!(near("same", &["same", "same"]), Some("same"));
    // A nearer name later still wins, and an equal one after it does not.
    assert_eq!(
        near("abcdef", &["abxyef", "abcdxf", "abcdyf"]),
        Some("abcdxf")
    );
}

#[test]
fn of_equally_near_names_one_the_name_begins_wins_and_then_the_first() {
    assert_eq!(near("Ki", &["kB", "KiB"]), Some("KiB"));
    assert_eq!(near("gi", &["GB", "GiB", "Gib"]), Some("GiB"));
    // Neither begins with it, so the first stays.
    assert_eq!(near("max", &["may", "mix"]), Some("may"));
    // A nearer name wins whether or not it begins with the name.
    assert_eq!(near("abcdef", &["abcdefg", "abcdxf"]), Some("abcdefg"));
    assert_eq!(near("abcdef", &["abcdefgh", "abcdxf"]), Some("abcdxf"));
    assert_eq!(
        near("abcdef", &["abcdxf", "abcdefgh", "abcdefg"]),
        Some("abcdefg")
    );
    // One that is begun stays against a later equal that is not.
    assert_eq!(near("abcdef", &["abcdefg", "abcdeg"]), Some("abcdefg"));
}

#[test]
fn a_name_known_as_it_is_written_is_its_own_nearest() {
    assert_eq!(near("trees", &["tree", "trees", "treess"]), Some("trees"));
}

#[test]
fn only_ascii_letters_are_folded_and_the_name_is_answered_as_known() {
    assert_eq!(near("NEWCODE", &["newCode"]), Some("newCode"));
    assert_eq!(near("Max", &["MAX", "max"]), Some("MAX"));
    // An accented capital is another letter, as is the Kelvin sign.
    assert_eq!(near("ÉCOLE", &["école"]), Some("école"));
    assert_eq!(near("ÀÉ", &["àé"]), None);
    assert_eq!(near("\u{212a}", &["k"]), Some("k"));
    assert_eq!(near("\u{212a}\u{212a}\u{212a}\u{212a}", &["kkkk"]), None);
}

#[test]
fn the_budget_counts_the_characters_of_the_misspelt_name() {
    // Six characters allow two edits: twelve bytes would allow four.
    assert_eq!(near("éééééé", &["éééézz"]), Some("éééézz"));
    assert_eq!(near("éééééé", &["ééézzz"]), None);
    assert_eq!(Budget::STANDARD.allows("éééééé"), 2);
    assert_eq!(Budget::STANDARD.allows("🦀🦀🦀"), 1);
}

#[test]
fn a_name_whose_length_alone_is_too_far_is_passed_over() {
    assert_eq!(near("abc", &["abcde"]), None);
    assert_eq!(near("abc", &["abcd"]), Some("abcd"));
    assert_eq!(near("abcdef", &["abcd"]), Some("abcd"));
    assert_eq!(near("abcdef", &["abc"]), None);
}

#[test]
fn an_empty_name_is_near_a_name_of_as_many_letters_as_it_allows() {
    assert_eq!(near("", &["ab", "a"]), Some("a"));
    assert_eq!(near("", &["ab"]), None);
    assert_eq!(near("", &[""]), Some(""));
}

#[test]
fn a_budget_allows_its_fewest_or_its_share_of_the_length() {
    assert_eq!(Budget::default(), Budget::STANDARD);
    assert_eq!(
        (
            Budget::STANDARD.fewest(),
            Budget::STANDARD.letters_per_edit()
        ),
        (1, 3)
    );
    let set = Budget::new(5, 0);
    assert_eq!((set.fewest(), set.letters_per_edit()), (5, 0));
    let allows = |budget: Budget, name: &str| budget.allows(name);
    assert_eq!(allows(Budget::STANDARD, ""), 1);
    assert_eq!(allows(Budget::STANDARD, "abcde"), 1);
    assert_eq!(allows(Budget::STANDARD, "abcdef"), 2);
    assert_eq!(allows(Budget::STANDARD, "abcdefgh"), 2);
    assert_eq!(allows(Budget::STANDARD, "abcdefghi"), 3);
    assert_eq!(allows(Budget::new(0, 0), "abcdefghi"), 0);
    assert_eq!(allows(Budget::new(2, 0), "abcdefghi"), 2);
    assert_eq!(allows(Budget::new(0, 4), "abcdefgh"), 2);
    assert_eq!(allows(Budget::new(5, 1), "abc"), 5);
}

#[test]
fn a_budget_that_adds_allows_its_fewest_and_its_share_of_the_length() {
    let adding = Budget::adding(2, 4);
    assert_eq!((adding.fewest(), adding.letters_per_edit()), (2, 4));
    assert!(adding.adds());
    assert!(!Budget::new(2, 4).adds());
    assert_ne!(adding, Budget::new(2, 4));
    let allowed = ["", "abc", "abcd", "abcdefg", "abcdefgh"].map(|name| adding.allows(name));
    assert_eq!(allowed, [2, 2, 3, 3, 4]);
    assert_eq!(Budget::adding(2, 0).allows("abcdefgh"), 2);
    assert_eq!(Budget::adding(0, 3).allows("éééééé"), 2);
    assert_eq!(Budget::adding(usize::MAX, 1).allows("abc"), usize::MAX);
    assert_eq!(
        nearest("abcd", ["axyz"], Budget::adding(2, 4)),
        Some("axyz")
    );
    assert_eq!(nearest("abcd", ["axyz"], Budget::new(2, 4)), None);
}

#[test]
fn a_tighter_or_a_looser_budget_moves_what_is_near() {
    assert_eq!(nearest("tress", ["trees"], Budget::new(0, 0)), None);
    assert_eq!(
        nearest("trees", ["trees"], Budget::new(0, 0)),
        Some("trees")
    );
    assert_eq!(nearest("abc", ["xyz"], Budget::new(3, 0)), Some("xyz"));
    assert_eq!(nearest("abc", ["xyz"], Budget::new(2, 0)), None);
    assert_eq!(nearest("abcd", ["abxy"], Budget::new(0, 2)), Some("abxy"));
}

#[test]
fn a_long_name_far_from_every_known_one_is_answered_without_counting_it() {
    let long = "a".repeat(1 << 20);
    assert_eq!(near(&long, &["a", "b"]), None);
}

#[test]
fn a_count_within_a_small_bound_takes_no_more_than_its_band() {
    // The whole table of two texts this long is ten billion cells; the
    // cells near its diagonal are a few hundred thousand.
    let long: Vec<char> = "ab".repeat(50_000).chars().collect();
    let mut changed = long.clone();
    if let Some(letter) = changed.get_mut(70_000) {
        *letter = 'c';
    }
    changed.push('d');
    assert_eq!(within(&long, &changed, 2), Some(2));
    assert_eq!(within(&long, &changed, 1), None);
}

// Each of these would count some billions of cells, which no test waits for.
#[test]
fn two_texts_whose_lengths_alone_are_too_far_apart_are_answered_uncounted() {
    let one = vec!['a'; 1 << 20];
    let other = vec!['a'; (1 << 20) + 2001];
    assert_eq!(within(&one, &other, 2000), None);
}

/// `length` letters of `a` and `b`, each as a generator of random numbers
/// from `seed` picks it, so that two such are as far apart compared as
/// they are with each letter taken for the other.
fn coin_tosses(seed: u64, length: usize) -> Vec<char> {
    let mut seeded = Seeded::new(seed);
    (0..length).map(|_| ['a', 'b'][seeded.below(2)]).collect()
}

#[test]
fn a_count_stops_at_the_first_row_whose_every_cell_is_past_the_bound() {
    let one = coin_tosses(1, 1 << 20);
    let other = coin_tosses(2, 1 << 20);
    assert_eq!(within(&one, &other, 1 << 11), None);
}
