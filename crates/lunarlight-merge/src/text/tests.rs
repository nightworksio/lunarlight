use super::*;

/// The settled part that says `text`.
fn clean(text: &str) -> Hunk {
    Hunk::Clean(text.to_owned())
}

/// The part where the base has `base`, ours `ours` and theirs `theirs`.
fn conflict(base: &str, ours: &str, theirs: &str) -> Hunk {
    Hunk::Conflict {
        base: base.to_owned(),
        ours: ours.to_owned(),
        theirs: theirs.to_owned(),
    }
}

/// The parts of `ours` and `theirs` merged over `base`, within the merge's
/// own limits.
fn hunks(base: &str, ours: &str, theirs: &str) -> Vec<Hunk> {
    merge_text(base, ours, theirs, &TextOptions::new())
        .unwrap()
        .hunks
}

#[test]
fn a_change_on_one_side_is_taken_and_changes_apart_are_both_taken() {
    assert_eq!(
        hunks("a\nb\nc\n", "A\nb\nc\n", "a\nb\nc\n"),
        [clean("A\nb\nc\n")]
    );
    assert_eq!(
        hunks("a\nb\nc\n", "a\nb\nc\n", "a\nb\nC\n"),
        [clean("a\nb\nC\n")]
    );
    assert_eq!(
        hunks("a\nb\nc\n", "A\nb\nc\n", "a\nb\nC\n"),
        [clean("A\nb\nC\n")]
    );
    assert_eq!(
        hunks("a\nb\nc\n", "b\nc\n", "a\nb\nc\nd\n"),
        [clean("b\nc\nd\n")]
    );
}

#[test]
fn texts_that_are_the_same_or_empty_merge_to_themselves() {
    assert_eq!(hunks("", "", ""), []);
    assert_eq!(hunks("a\n", "a\n", "a\n"), [clean("a\n")]);
    assert_eq!(hunks("a\n", "", ""), []);
    assert_eq!(hunks("", "a", "a"), [clean("a")]);
    let merged = merge_text("", "", "", &TextOptions::new()).unwrap();
    assert!(merged.clean);
    assert_eq!(merged.text(), Some(String::new()));
    assert_eq!(merged.written(&Markers::new("ours", "theirs")), "");
}

#[test]
fn changes_that_overlap_or_touch_are_one_conflict() {
    assert_eq!(
        hunks("a\nb\nc\n", "a\nX\nc\n", "a\nY\nc\n"),
        [clean("a\n"), conflict("b\n", "X\n", "Y\n"), clean("c\n")]
    );
    // Ours changed the first line and theirs the second: no line both kept
    // is between them.
    assert_eq!(
        hunks("a\nb\nc\n", "X\nb\nc\n", "a\nY\nc\n"),
        [conflict("a\nb\n", "X\nb\n", "a\nY\n"), clean("c\n")]
    );
    // A line put in right where the other side's change ends.
    assert_eq!(
        hunks("a\nb\n", "X\nb\n", "a\nnew\nb\n"),
        [conflict("a\n", "X\n", "a\nnew\n"), clean("b\n")]
    );
    // Both sides came to the same lines.
    assert_eq!(hunks("a\nb\n", "X\nb\n", "X\nb\n"), [clean("X\nb\n")]);
}

#[test]
fn a_run_takes_in_every_change_that_touches_it() {
    // A change within the other side's.
    assert_eq!(
        hunks("a\nb\nc\nd\n", "A\nB\nC\nd\n", "a\nX\nc\nd\n"),
        [
            conflict("a\nb\nc\n", "A\nB\nC\n", "a\nX\nc\n"),
            clean("d\n")
        ]
    );
    // Changes of the two sides in turn, each right after the other's.
    assert_eq!(
        hunks("a\nb\nc\nd\ne\n", "A\nb\nC\nd\ne\n", "a\nB\nc\nD\ne\n"),
        [
            conflict("a\nb\nc\nd\n", "A\nb\nC\nd\n", "a\nB\nc\nD\n"),
            clean("e\n")
        ]
    );
    // A change of one side between two of the other's, a line both kept
    // on either side of it.
    assert_eq!(
        hunks("a\nb\nc\nd\ne\n", "a\nb\nC\nd\ne\n", "A\nb\nc\nd\nE\n"),
        [clean("A\nb\nC\nd\nE\n")]
    );
    assert_eq!(
        hunks("a\nb\nc\nd\ne\n", "A\nb\nc\nd\nE\n", "a\nb\nC\nd\ne\n"),
        [clean("A\nb\nC\nd\nE\n")]
    );
    // The line both end with is kept as the last of each, so a line put
    // in after it touches no change before it.
    assert_eq!(
        hunks("x\na\n", "y\na\na\n", "x\na\nz\n"),
        [clean("y\na\na\nz\n")]
    );
}

/// The run of the lines `base` of the base, with the last change each side
/// has in it.
fn run<'c>(base: Range<usize>, ours: Option<&'c Change>, theirs: Option<&'c Change>) -> Run<'c> {
    Run { base, ours, theirs }
}

#[test]
fn the_changes_of_both_sides_are_runs_in_the_order_of_the_base() {
    let change = |base: Range<usize>, side: Range<usize>| Change { base, side };
    let ours = [change(0..1, 0..1), change(4..4, 4..5), change(8..9, 9..10)];
    let theirs = [change(1..3, 1..2), change(4..5, 3..3), change(6..7, 4..5)];
    let [first, second, third] = &ours;
    let [one, two, three] = &theirs;
    assert_eq!(
        runs(&ours, &theirs),
        [
            // Theirs starts right where ours ends.
            run(0..3, Some(first), Some(one)),
            // Both start at one line, a line past the run before.
            run(4..5, Some(second), Some(two)),
            // A line both kept is before each of these.
            run(6..7, None, Some(three)),
            run(8..9, Some(third), None),
        ]
    );
    // A run ends where the change that goes furthest does, and holds the
    // last change of each side.
    let wide = [change(0..4, 0..1)];
    let within = [change(1..2, 1..2), change(4..4, 4..5)];
    let [last] = &wide;
    let [_, latest] = &within;
    assert_eq!(runs(&wide, &within), [run(0..4, Some(last), Some(latest))]);
    assert_eq!(runs(&within, &wide), [run(0..4, Some(latest), Some(last))]);
    assert_eq!(runs(&[], &[]), Vec::<Run<'_>>::new());
}

#[test]
fn a_line_is_its_bytes_with_its_line_end() {
    // Theirs changed the line end of the first line alone.
    assert_eq!(
        hunks("a\nb\n", "a\nB\n", "a\r\nb\n"),
        [conflict("a\nb\n", "a\nB\n", "a\r\nb\n")]
    );
    assert_eq!(
        hunks("a\nb\nc\n", "a\nb\nC\n", "a\r\nb\nc\n"),
        [clean("a\r\nb\nC\n")]
    );
    // A lone carriage return ends no line.
    assert_eq!(hunks("a\rb\n", "a\rb\n", "a\rB\n"), [clean("a\rB\n")]);
    // The last line is another line with a line end than without.
    assert_eq!(hunks("a\nb", "a\nb\n", "a\nb"), [clean("a\nb\n")]);
    assert_eq!(
        hunks("a\nb", "a\nb\n", "a\nB"),
        [clean("a\n"), conflict("b", "b\n", "B")]
    );
}

#[test]
fn a_merge_says_whether_it_is_clean_and_is_a_text_only_then() {
    let merged = merge_text("a\nb\n", "a\nB\n", "a\nb\n", &TextOptions::new()).unwrap();
    assert!(merged.clean);
    assert_eq!(merged.text().as_deref(), Some("a\nB\n"));
    assert!(merged.hunks.iter().all(Hunk::is_clean));
    let merged = merge_text("a\nb\n", "a\nX\n", "a\nY\n", &TextOptions::new()).unwrap();
    assert!(!merged.clean);
    assert_eq!(merged.text(), None);
    assert_eq!(
        merged.hunks.iter().map(Hunk::is_clean).collect::<Vec<_>>(),
        [true, false]
    );
}

#[test]
fn a_conflict_is_written_between_markers_with_their_labels() {
    let merged = TextMerge {
        hunks: vec![clean("a\n"), conflict("b\n", "X\n", "Y\n"), clean("c\n")],
        clean: false,
    };
    assert_eq!(
        merged.written(&Markers::new("mine", "yours")),
        "a\n<<<<<<< mine\nX\n=======\nY\n>>>>>>> yours\nc\n"
    );
    assert_eq!(
        merged.written(&Markers::new("mine", "yours").base("before")),
        "a\n<<<<<<< mine\nX\n||||||| before\nb\n=======\nY\n>>>>>>> yours\nc\n"
    );
    // An empty label is a marker alone, and a label is one line.
    assert_eq!(
        merged.written(&Markers::new("", "yours\nmore").base("")),
        "a\n<<<<<<<\nX\n|||||||\nb\n=======\nY\n>>>>>>> yours\nc\n"
    );
    assert_eq!(Markers::new("a\rb", "\nc"), Markers::new("a", ""));
    assert_eq!(
        Markers::new("a", "b").base("c\r\nd"),
        Markers::new("a", "b").base("c")
    );
    assert_ne!(Markers::new("a", "b").base(""), Markers::new("a", "b"));
}

#[test]
fn a_marker_ends_as_the_first_line_that_has_a_line_end_does() {
    let written = |hunks: Vec<Hunk>| {
        let merged = TextMerge {
            hunks,
            clean: false,
        };
        merged.written(&Markers::new("o", "t").base("b"))
    };
    assert_eq!(
        written(vec![clean("a\r\n"), conflict("b\n", "X\n", "Y\n")]),
        "a\r\n<<<<<<< o\r\nX\n||||||| b\r\nb\n=======\r\nY\n>>>>>>> t\r\n"
    );
    // A conflict is read in the order it is written: ours, the base,
    // theirs.
    assert_eq!(
        written(vec![conflict("b\n", "X\r\n", "Y\n")]),
        "<<<<<<< o\r\nX\r\n||||||| b\r\nb\n=======\r\nY\n>>>>>>> t\r\n"
    );
    assert_eq!(
        written(vec![conflict("b\r\n", "X", "Y\n")]),
        "<<<<<<< o\r\nX\r\n||||||| b\r\nb\r\n=======\r\nY\n>>>>>>> t\r\n"
    );
    assert_eq!(
        written(vec![conflict("b", "X", "Y\r\n")]),
        "<<<<<<< o\r\nX\r\n||||||| b\r\nb\r\n=======\r\nY\r\n>>>>>>> t\r\n"
    );
    assert_eq!(
        written(vec![conflict("b\n", "X", "Y\r\n")]),
        "<<<<<<< o\nX\n||||||| b\nb\n=======\nY\r\n>>>>>>> t\n"
    );
    // A text that starts with a line end has nothing before it.
    assert_eq!(
        written(vec![conflict("", "\nX\r\n", "")]),
        "<<<<<<< o\n\nX\r\n||||||| b\n=======\n>>>>>>> t\n"
    );
    // No line has a line end: each part is given one before the marker
    // after it, and so is a settled part.
    assert_eq!(
        written(vec![clean("a"), conflict("b", "X", "Y")]),
        "a\n<<<<<<< o\nX\n||||||| b\nb\n=======\nY\n>>>>>>> t\n"
    );
    assert_eq!(
        written(vec![conflict("", "", "")]),
        "<<<<<<< o\n||||||| b\n=======\n>>>>>>> t\n"
    );
}

#[test]
fn texts_past_a_limit_are_refused_by_the_limit_and_the_text() {
    let within = |lines, edits| TextOptions::new().limits(Limits::new().lines(lines).edits(edits));
    let refused = |texts: [&str; 3], options: TextOptions| {
        let [base, ours, theirs] = texts;
        let error = merge_text(base, ours, theirs, &options).unwrap_err();
        (error.kind(), error.version(), error.reason().most())
    };
    let lines = "too_many_lines";
    assert_eq!(
        refused(["a\nb\nc", "", ""], within(2, 9)),
        (lines, Version::Base, 2)
    );
    assert_eq!(
        refused(["", "a\nb\nc\n", ""], within(2, 9)),
        (lines, Version::Ours, 2)
    );
    assert_eq!(
        refused(["", "", "a\nb\nc\n"], within(2, 9)),
        (lines, Version::Theirs, 2)
    );
    assert_eq!(
        refused(["a", "", ""], within(0, 9)),
        (lines, Version::Base, 0)
    );
    assert!(merge_text("a\nb\n", "a\nb", "a\nb\n", &within(2, 9)).is_ok());
    assert!(merge_text("", "", "", &within(0, 0)).is_ok());
    let edits = "too_many_edits";
    assert_eq!(
        refused(["a\n", "b\n", "a\n"], within(9, 1)),
        (edits, Version::Ours, 1)
    );
    assert_eq!(
        refused(["a\n", "a\n", "b\n"], within(9, 1)),
        (edits, Version::Theirs, 1)
    );
    assert_eq!(
        refused(["a\n", "b\n", "c\n"], within(9, 1)),
        (edits, Version::Ours, 1)
    );
    assert_eq!(
        refused(["a\n", "", "a\n"], within(9, 0)),
        (edits, Version::Ours, 0)
    );
    assert!(merge_text("a\n", "b\n", "c\n", &within(9, 2)).is_ok());
    // The lines both keep between two changes are no edits.
    let (kept, changed) = ("x\na\nb\ny\n", "p\na\nb\nq\n");
    assert!(merge_text(kept, kept, changed, &within(9, 4)).is_ok());
    assert_eq!(
        refused([kept, kept, changed], within(9, 3)),
        (edits, Version::Theirs, 3)
    );
    assert!(merge_text("a\n", "a\n", "a\n", &within(1, 0)).is_ok());
}

#[test]
fn the_options_hold_their_limits() {
    assert_eq!(TextOptions::new(), TextOptions::default());
    assert_eq!(TextOptions::new().within(), Limits::new());
    let limits = Limits::new().lines(1).edits(2);
    assert_eq!(TextOptions::new().limits(limits).within(), limits);
}

#[test]
fn a_debug_says_how_long_each_part_is_and_never_what_it_says() {
    let merged = TextMerge {
        hunks: vec![clean("hunter2\n"), conflict("pass", "word!", "secret")],
        clean: false,
    };
    assert_eq!(
        format!("{merged:?}"),
        "TextMerge { hunks: [Clean { bytes: 8 }, Conflict { base: 4, ours: 5, theirs: 6 }], clean: false }"
    );
}

#[test]
fn the_text_of_lines_a_text_does_not_have_is_empty() {
    let mut seen = BTreeMap::new();
    let read = Read::of("a\nb\n", &mut seen, 2).unwrap();
    assert_eq!(read.lines(&(0..1)), "a\n");
    assert_eq!(read.lines(&(1..2)), "b\n");
    assert_eq!(read.lines(&(0..2)), "a\nb\n");
    assert_eq!(read.lines(&(1..1)), "");
    assert_eq!(read.lines(&(0..0)), "");
    assert_eq!(read.lines(&(2..2)), "");
    // Lines that end before they start are none.
    let last = read.numbers.len();
    assert_eq!(read.lines(&(last..1)), "");
    assert_eq!(read.numbers, [0, 1]);
    assert_eq!(seen.len(), 2);
    // The same line is known by the same number in another text.
    let other = Read::of("b\nc\nb\n", &mut seen, 3).unwrap();
    assert_eq!(other.numbers, [1, 2, 1]);
    assert!(Read::of("b\nc\nb\n", &mut seen, 2).is_none());
}

#[test]
fn a_run_ends_in_a_side_past_its_last_change_and_what_it_keeps_after() {
    let change = Change {
        base: 2..3,
        side: 2..6,
    };
    assert_eq!(side_end(2, &(2..5), Some(&change)), 8);
    assert_eq!(side_end(2, &(2..3), Some(&change)), 6);
    assert_eq!(side_end(4, &(2..5), None), 7);
    assert_eq!(side_end(4, &(2..2), None), 4);
}
