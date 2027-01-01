//! A layer whose crates are ranked: which of its own layer a crate may
//! name.

use super::*;

/// A table of another workspace whose lowest layer has three ranks: a
/// crate at each, a second at the middle one, an adapter a rank above what
/// it adapts, and a crate at the lowest whose row lists one of a higher
/// rank and one of a higher layer. The layer above has two ranks, the
/// lower of which is below every rank but the lowest of the layer beneath
/// it.
const RANKED: Table<Tier> = Table {
    rows: &[
        Row::new("base", Tier::Model, Role::Core),
        Row {
            rank: 1,
            ..Row::new("over", Tier::Model, Role::Core)
        },
        Row {
            rank: 1,
            ..Row::new("beside", Tier::Model, Role::Core)
        },
        Row {
            rank: 2,
            ..Row::new("top", Tier::Model, Role::Core)
        },
        Row {
            rank: 1,
            ..Row::new("base-impl", Tier::Model, Role::Adapter { of: "base" })
        },
        Row {
            siblings: &["top", "work"],
            ..Row::new("listed", Tier::Model, Role::Core)
        },
        Row::new("work", Tier::Work, Role::Core),
        Row {
            rank: 1,
            ..Row::new("work-over", Tier::Work, Role::Core)
        },
    ],
    file: "crates/arch/src/ranked.rs",
    ..FOREIGN
};

/// What the layers say of the one edge `from` to `to`.
fn judged(from: &str, to: &str, kind: Kind) -> Vec<Violation> {
    violations(&RANKED, &members(&RANKED, &[(from, dependency(to, kind))]))
}

#[test]
fn a_crate_names_a_lower_rank_of_its_own_layer() {
    for kind in [Kind::Normal, Kind::Dev, Kind::Build] {
        for (from, to) in [
            ("over", "base"),
            ("top", "over"),
            ("top", "base"),
            ("work-over", "work"),
        ] {
            assert_eq!(judged(from, to, kind), [], "{from} -> {to}, {kind}");
        }
    }
}

#[test]
fn a_crate_names_neither_its_own_rank_nor_a_higher_one_of_its_layer() {
    for kind in [Kind::Normal, Kind::Dev, Kind::Build] {
        for (from, to) in [
            ("over", "beside"),
            ("base", "listed"),
            ("base", "over"),
            ("over", "top"),
            ("base", "top"),
            ("work", "work-over"),
        ] {
            assert_eq!(
                judged(from, to, kind),
                [sideways(from, to)],
                "{from} -> {to}, {kind}"
            );
        }
    }
}

#[test]
fn a_layer_comes_before_a_rank() {
    // The lowest rank of the higher layer names the highest of the lower.
    assert_eq!(judged("work", "top", Kind::Normal), []);
    assert_eq!(judged("work-over", "top", Kind::Normal), []);
    // A higher rank of the lower layer does not name the higher layer.
    assert_eq!(judged("top", "work", Kind::Normal), [upward("top", "work")]);
    assert_eq!(
        judged("over", "work", Kind::Normal),
        [upward("over", "work")]
    );
    assert_eq!(
        judged("base", "work-over", Kind::Normal),
        [upward("base", "work-over")]
    );
}

#[test]
fn a_row_lists_a_crate_of_its_layer_whatever_its_rank_and_none_of_another() {
    assert_eq!(judged("listed", "top", Kind::Dev), []);
    assert_eq!(judged("listed", "top", Kind::Normal), []);
    assert_eq!(
        judged("listed", "over", Kind::Normal),
        [sideways("listed", "over")],
        "a rank the row does not list"
    );
    assert_eq!(
        judged("listed", "work", Kind::Normal),
        [upward("listed", "work")],
        "a row lists no crate of a higher layer into reach"
    );
}

#[test]
fn an_adapter_a_rank_above_what_it_adapts_is_held_as_any_adapter() {
    assert_eq!(judged("base-impl", "base", Kind::Normal), []);
    assert_eq!(judged("top", "base-impl", Kind::Dev), []);
    assert_eq!(
        judged("top", "base-impl", Kind::Normal),
        [Violation::Adapter {
            from: "top".to_owned(),
            to: "base-impl".to_owned(),
            kind: Kind::Normal,
            table: "crates/arch/src/ranked.rs",
        }]
    );
    assert_eq!(
        judged("over", "base-impl", Kind::Dev),
        [sideways("over", "base-impl")],
        "an adapter at its own rank is no lower"
    );
    assert_eq!(
        judged("base", "base-impl", Kind::Dev),
        [sideways("base", "base-impl")],
        "what is adapted names its adapter only where its row lists it"
    );
}

/// A table of another workspace whose ranks are held to what its crates
/// name: `a`, `b` and `c` one above another, `d` beside `a`, `kit`, what
/// its tests are written with, `sib`, whose row lists `c`, `over`, whose
/// tests run over `c`, and a layer above of two ranks.
const TIGHT: Table<Tier> = Table {
    rows: &[
        Row::new("a", Tier::Model, Role::Core),
        Row {
            rank: 1,
            ..Row::new("b", Tier::Model, Role::Core)
        },
        Row {
            rank: 2,
            ..Row::new("c", Tier::Model, Role::Core)
        },
        Row::new("d", Tier::Model, Role::Core),
        Row::new("kit", Tier::Model, Role::Core),
        Row {
            siblings: &["c"],
            ..Row::new("sib", Tier::Model, Role::Core)
        },
        Row {
            tested_over: &["c"],
            ..Row::new("over", Tier::Model, Role::Core)
        },
        Row::new("w", Tier::Work, Role::Core),
        Row {
            rank: 1,
            ..Row::new("w1", Tier::Work, Role::Core)
        },
    ],
    file: "crates/arch/src/tight.rs",
    tested_with: &["kit"],
    ..FOREIGN
};

fn rank(name: &str, rank: u8, due: u8) -> Violation {
    Violation::Rank {
        name: name.to_owned(),
        rank,
        due,
        table: "crates/arch/src/tight.rs",
    }
}

/// The ranks `TIGHT`'s crates break when each names what gives it its
/// rank, and `more` besides.
fn held(more: &[(&str, Dependency)]) -> Vec<Violation> {
    let mut edges = vec![
        ("b", dependency("a", Kind::Normal)),
        ("c", dependency("b", Kind::Normal)),
        ("w1", dependency("w", Kind::Normal)),
    ];
    edges.extend(more.iter().cloned());
    ranks(&TIGHT, &members(&TIGHT, &edges))
}

#[test]
fn a_rank_is_one_above_the_highest_a_crate_names_in_its_layer() {
    assert_eq!(held(&[]), []);
    // The highest it names, whichever it names first.
    assert_eq!(held(&[("c", dependency("a", Kind::Normal))]), []);
    let first = members(
        &TIGHT,
        &[
            ("b", dependency("a", Kind::Normal)),
            ("c", dependency("a", Kind::Normal)),
            ("c", dependency("b", Kind::Normal)),
            ("w1", dependency("w", Kind::Normal)),
        ],
    );
    assert_eq!(ranks(&TIGHT, &first), []);
    assert_eq!(
        held(&[("a", dependency("d", Kind::Normal))]),
        [rank("a", 0, 1)],
        "a crate that names its own rank is a rank too low"
    );
    assert_eq!(
        held(&[("b", dependency("c", Kind::Normal))]),
        [rank("b", 1, 3)]
    );
    assert_eq!(
        held(&[("d", dependency("b", Kind::Normal))]),
        [rank("d", 0, 2)]
    );
}

#[test]
fn a_crate_that_names_none_of_its_layer_is_at_the_lowest_rank() {
    assert_eq!(
        ranks(&TIGHT, &members(&TIGHT, &[])),
        [rank("b", 1, 0), rank("c", 2, 0), rank("w1", 1, 0)],
        "each crate above the lowest rank, in the order of the packages"
    );
    assert_eq!(
        ranks(
            &TIGHT,
            &members(
                &TIGHT,
                &[
                    ("b", dependency("a", Kind::Normal)),
                    ("c", dependency("a", Kind::Normal)),
                    ("w1", dependency("w", Kind::Normal)),
                ]
            )
        ),
        [rank("c", 2, 1)],
        "a crate that names a lower rank than it might is a rank too high"
    );
}

#[test]
fn a_rank_is_counted_from_every_kind_of_dependency() {
    for kind in [Kind::Normal, Kind::Dev, Kind::Build] {
        assert_eq!(
            held(&[("d", dependency("a", kind))]),
            [rank("d", 0, 1)],
            "{kind}"
        );
    }
    let optional = Dependency {
        optional: true,
        ..dependency("a", Kind::Normal)
    };
    assert_eq!(held(&[("d", optional)]), [rank("d", 0, 1)]);
}

#[test]
fn a_rank_is_counted_from_no_crate_of_another_layer() {
    // The highest rank of the layer below, and a rank of the layer above.
    assert_eq!(held(&[("w", dependency("c", Kind::Normal))]), []);
    assert_eq!(held(&[("w1", dependency("c", Kind::Normal))]), []);
    assert_eq!(held(&[("a", dependency("w1", Kind::Normal))]), []);
    assert_eq!(held(&[("c", dependency("w1", Kind::Normal))]), []);
}

#[test]
fn a_rank_is_not_counted_from_the_crate_itself() {
    assert_eq!(held(&[("a", dependency("a", Kind::Dev))]), []);
    assert_eq!(held(&[("c", dependency("c", Kind::Dev))]), []);
}

#[test]
fn a_rank_is_not_counted_from_what_tests_are_written_with() {
    assert_eq!(held(&[("a", dependency("kit", Kind::Dev))]), []);
    for kind in [Kind::Normal, Kind::Build] {
        assert_eq!(
            held(&[("a", dependency("kit", kind))]),
            [rank("a", 0, 1)],
            "{kind}"
        );
    }
    assert_eq!(
        held(&[("a", dependency("d", Kind::Dev))]),
        [rank("a", 0, 1)],
        "a test's dependency on any other crate is counted"
    );
}

#[test]
fn a_rank_is_not_counted_from_what_the_row_says_its_tests_run_over() {
    assert_eq!(held(&[("over", dependency("c", Kind::Dev))]), []);
    for kind in [Kind::Normal, Kind::Build] {
        assert_eq!(
            held(&[("over", dependency("c", kind))]),
            [rank("over", 0, 3)],
            "{kind}"
        );
    }
    assert_eq!(
        held(&[("over", dependency("b", Kind::Dev))]),
        [rank("over", 0, 2)],
        "a test's dependency on any other crate is counted"
    );
    assert_eq!(
        held(&[("d", dependency("c", Kind::Dev))]),
        [rank("d", 0, 3)],
        "a row that does not list it is counted from it"
    );
}

#[test]
fn a_crate_names_what_its_row_says_its_tests_run_over_for_them_alone() {
    let named = |from: &str, kind| -> Vec<Violation> {
        violations(&TIGHT, &members(&TIGHT, &[(from, dependency("c", kind))]))
            .into_iter()
            .filter(|found| !matches!(found, Violation::Rank { .. }))
            .collect()
    };
    assert_eq!(named("over", Kind::Dev), []);
    for kind in [Kind::Normal, Kind::Build] {
        assert_eq!(named("over", kind), [sideways("over", "c")], "{kind}");
    }
    assert_eq!(
        named("d", Kind::Dev),
        [sideways("d", "c")],
        "a row that does not list it may not name it for its tests either"
    );
}

#[test]
fn a_rank_is_not_counted_from_a_sibling_the_row_lists() {
    assert_eq!(held(&[("sib", dependency("c", Kind::Normal))]), []);
    assert_eq!(
        held(&[("sib", dependency("b", Kind::Normal))]),
        [rank("sib", 0, 2)]
    );
    assert_eq!(
        held(&[
            ("sib", dependency("c", Kind::Normal)),
            ("sib", dependency("a", Kind::Normal)),
        ]),
        [rank("sib", 0, 1)],
        "what it names beside the sibling is counted"
    );
}

#[test]
fn a_rank_is_counted_from_placed_crates_alone() {
    assert_eq!(held(&[("a", dependency("serde", Kind::Normal))]), []);
    let mut workspace = members(
        &TIGHT,
        &[
            ("b", dependency("a", Kind::Normal)),
            ("c", dependency("b", Kind::Normal)),
            ("w1", dependency("w", Kind::Normal)),
        ],
    );
    workspace.packages.push(Package {
        name: "new".to_owned(),
        dependencies: vec![dependency("c", Kind::Normal)],
        ..Package::default()
    });
    assert_eq!(
        ranks(&TIGHT, &workspace),
        [],
        "the layers' rule names a crate with no row"
    );
}

#[test]
fn a_table_that_writes_no_rank_holds_where_no_crate_names_its_own_layer() {
    let downward = foreign(&[
        ("cli", dependency("work", Kind::Normal)),
        ("work", dependency("model", Kind::Normal)),
    ]);
    assert_eq!(ranks(&FOREIGN, &downward), []);
}

/// A layer of the three highest ranks there are, each naming the one
/// before it but the first, which names none.
const FAR: Table<Tier> = Table {
    rows: &[
        Row {
            rank: 254,
            ..Row::new("far", Tier::Model, Role::Core)
        },
        Row {
            rank: 255,
            ..Row::new("farther", Tier::Model, Role::Core)
        },
        Row {
            rank: 255,
            ..Row::new("farthest", Tier::Model, Role::Core)
        },
    ],
    ..TIGHT
};

#[test]
fn the_highest_rank_there_is_names_its_own_and_is_not_counted_past_it() {
    let workspace = members(
        &FAR,
        &[
            ("farther", dependency("far", Kind::Normal)),
            ("farthest", dependency("farther", Kind::Normal)),
        ],
    );
    assert_eq!(ranks(&FAR, &workspace), [rank("far", 254, 0)]);
}
