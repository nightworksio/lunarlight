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
