use super::*;

/// A key, and a value, of the maps merged here.
type Text = &'static str;

/// A map of `pairs`.
fn map<V: Clone>(pairs: &[(Text, V)]) -> BTreeMap<Text, V> {
    pairs.iter().cloned().collect()
}

/// The conflict over `key` of `kind`, as each map holds the key.
fn conflict(key: Text, held: [Option<Text>; 3], kind: ConflictKind) -> Conflict<Text, Text, Text> {
    let [base, ours, theirs] = held;
    Conflict {
        key,
        base,
        ours,
        theirs,
        kind,
    }
}

#[test]
fn a_change_on_one_side_survives_whichever_side_it_is_on() {
    let base = map(&[("edited", "a"), ("kept", "k"), ("removed", "r")]);
    let changed = map(&[("added", "n"), ("edited", "b"), ("kept", "k")]);
    let settled = map(&[("added", "n"), ("edited", "b"), ("kept", "k")]);
    for (ours, theirs) in [(&changed, &base), (&base, &changed)] {
        let merged = merge(&base, ours, theirs, &Equal);
        assert_eq!(merged.merged, settled);
        assert_eq!(merged.conflicts, vec![]);
        assert!(merged.is_clean());
    }
}

#[test]
fn the_same_change_on_both_sides_is_no_conflict() {
    let base = map(&[("edited", "a"), ("removed", "r")]);
    let both = map(&[("added", "n"), ("edited", "b")]);
    let merged = merge(&base, &both, &both, &Equal);
    assert_eq!(merged.merged, both);
    assert!(merged.is_clean());
}

#[test]
fn each_way_two_sides_disagree_is_a_conflict_of_its_kind_and_no_value_is_taken() {
    let base = map(&[("edited", "a"), ("ours-gone", "b"), ("theirs-gone", "c")]);
    let ours = map(&[("added", "x"), ("edited", "x"), ("theirs-gone", "x")]);
    let theirs = map(&[("added", "y"), ("edited", "y"), ("ours-gone", "y")]);
    let merged = merge(&base, &ours, &theirs, &Equal);
    assert_eq!(merged.merged, BTreeMap::new());
    assert!(!merged.is_clean());
    assert_eq!(
        merged.conflicts,
        vec![
            conflict(
                "added",
                [None, Some("x"), Some("y")],
                ConflictKind::BothAdded
            ),
            conflict(
                "edited",
                [Some("a"), Some("x"), Some("y")],
                ConflictKind::BothEdited
            ),
            conflict(
                "ours-gone",
                [Some("b"), None, Some("y")],
                ConflictKind::EditedAndDeleted {
                    deleted: Side::Ours,
                },
            ),
            conflict(
                "theirs-gone",
                [Some("c"), Some("x"), None],
                ConflictKind::EditedAndDeleted {
                    deleted: Side::Theirs,
                },
            ),
        ]
    );
}

#[test]
fn a_merge_of_a_map_with_itself_is_that_map() {
    let all = map(&[("a", 1), ("b", 2)]);
    let merged = merge(&all, &all, &all, &Equal);
    assert_eq!(merged.merged, all);
    assert!(merged.is_clean());
    let none: BTreeMap<&str, i32> = BTreeMap::new();
    assert_eq!(merge(&none, &none, &none, &Equal).merged, none);
}

/// A base of each value's length, which stands for a digest: a side changed
/// a key where its value is of another length, and two values are the same
/// where they start alike.
struct ByLength;

impl Judge<Text, usize, Text> for ByLength {
    fn changed(&self, _: &Text, base: Option<&usize>, side: Option<&Text>) -> bool {
        base.copied() != side.map(|side| side.len())
    }

    fn same(&self, a: &Text, b: &Text) -> bool {
        a.chars().next() == b.chars().next()
    }
}

#[test]
fn the_judge_decides_what_a_change_is_and_what_the_same_is() {
    let base = map(&[("alike", 1), ("apart", 1), ("still", 3)]);
    let ours = map(&[("alike", "xy"), ("apart", "xy"), ("still", "abc")]);
    let theirs = map(&[("alike", "xz"), ("apart", "yz"), ("still", "xyz")]);
    let merged = merge(&base, &ours, &theirs, &ByLength);
    // What the judge calls unchanged is as ours holds it, and what it
    // calls the same is too.
    assert_eq!(merged.merged, map(&[("alike", "xy"), ("still", "abc")]));
    assert_eq!(
        merged.conflicts,
        vec![Conflict {
            key: "apart",
            base: Some(1),
            ours: Some("xy"),
            theirs: Some("yz"),
            kind: ConflictKind::BothEdited,
        }]
    );
}

/// A judge to whom everything changed and nothing is the same.
struct Restless;

impl Judge<Text, Text, Text> for Restless {
    fn changed(&self, _: &Text, base: Option<&Text>, side: Option<&Text>) -> bool {
        assert!(base.is_some() || side.is_some(), "nothing became nothing");
        true
    }

    fn same(&self, _: &Text, _: &Text) -> bool {
        false
    }
}

#[test]
fn a_judge_is_never_asked_about_a_key_neither_holds() {
    let none = BTreeMap::new();
    let one = map(&[("key", "a")]);
    // Ours added it and theirs holds nothing, as the base does: theirs did
    // not change it, whatever the judge would say.
    assert_eq!(merge(&none, &one, &none, &Restless).merged, one);
    assert_eq!(merge(&none, &none, &one, &Restless).merged, one);
    // Both removed it: there is nothing to choose between.
    let merged = merge(&one, &none, &none, &Restless);
    assert_eq!(merged.merged, none);
    assert!(merged.is_clean());
    // Both hold it as the base does, and the judge calls that a change to
    // values that are not the same.
    let merged = merge(&one, &one, &one, &Restless);
    assert_eq!(merged.merged, none);
    assert_eq!(
        merged.conflicts,
        vec![conflict("key", [Some("a"); 3], ConflictKind::BothEdited)]
    );
}

#[test]
fn a_side_and_a_kind_are_named_and_seen_from_the_other_side() {
    assert_eq!(Side::ALL.map(Side::name), ["ours", "theirs"]);
    assert_eq!(Side::ALL.map(Side::other), [Side::Theirs, Side::Ours]);
    let gone = |deleted| ConflictKind::EditedAndDeleted { deleted };
    let kinds = [
        (
            ConflictKind::BothEdited,
            "both_edited",
            None,
            ConflictKind::BothEdited,
        ),
        (
            gone(Side::Ours),
            "edited_and_deleted",
            Some(Side::Ours),
            gone(Side::Theirs),
        ),
        (
            gone(Side::Theirs),
            "edited_and_deleted",
            Some(Side::Theirs),
            gone(Side::Ours),
        ),
        (
            ConflictKind::BothAdded,
            "both_added",
            None,
            ConflictKind::BothAdded,
        ),
    ];
    for (kind, name, deleted, swapped) in kinds {
        assert_eq!(kind.name(), name);
        assert_eq!(kind.deleted(), deleted);
        assert_eq!(kind.swapped(), swapped);
    }
    let all = map(&[("a", 1)]);
    assert!(Judge::<&str, i32, i32>::same(&Equal, &1, &1));
    assert!(!Judge::<&str, i32, i32>::same(&Equal, &1, &2));
    assert!(!Equal.changed(&"a", all.get("a"), all.get("a")));
    assert!(Equal.changed(&"a", all.get("a"), None));
    assert!(Equal.changed(&"a", None, all.get("a")));
    assert!(Equal.changed(&"a", all.get("a"), Some(&2)));
}
