//! The outside crates a crate may name: those its layer lists, or its own
//! row.

use super::*;

fn outside(from: &str, to: &str) -> Violation {
    Violation::Outside {
        from: from.to_owned(),
        to: to.to_owned(),
        table: "crates/lunarlight-arch/src/table.rs",
    }
}

#[test]
fn a_core_crate_names_only_the_outside_crates_its_layer_lists() {
    // `regex` is on the engines' list and not on the base's.
    let workspace = with("lunarlight-redact", dependency("regex", Kind::Normal));
    assert_eq!(violations(&TABLE, &workspace), []);
    for kind in [Kind::Normal, Kind::Build] {
        let workspace = with("lunarlight-secret", dependency("regex", kind));
        assert_eq!(
            violations(&TABLE, &workspace),
            [outside("lunarlight-secret", "regex")],
            "{kind}"
        );
    }
    let optional = Dependency {
        optional: true,
        ..dependency("regex", Kind::Normal)
    };
    assert_eq!(
        violations(&TABLE, &with("lunarlight-secret", optional)),
        [outside("lunarlight-secret", "regex")],
        "a feature that is off by default is still what the crate may bring"
    );
}

#[test]
fn a_test_an_adapter_a_binding_and_the_tooling_may_name_any_outside_crate() {
    let tested = with("lunarlight-secret", dependency("regex", Kind::Dev));
    assert_eq!(violations(&TABLE, &tested), []);
    for free in [
        "lunarlight-egress-reqwest",
        "lunarlight-wasm",
        "lunarlight-arch",
    ] {
        let workspace = with(free, dependency("no-such-crate", Kind::Normal));
        assert_eq!(violations(&TABLE, &workspace), [], "{free}");
    }
}

#[test]
fn every_core_crate_is_held_to_a_list() {
    for name in table::core_crates() {
        let workspace = with(name, dependency("no-such-crate", Kind::Normal));
        let own = table::component(name).is_some_and(|row| row.outside.is_some());
        let expected = if own {
            unlisted_by_row(name, "no-such-crate")
        } else {
            outside(name, "no-such-crate")
        };
        assert_eq!(violations(&TABLE, &workspace), [expected]);
    }
}

#[test]
fn a_layer_the_table_does_not_list_is_held_to_no_list() {
    let listed = foreign(&[
        ("model", dependency("serde", Kind::Normal)),
        ("model", dependency("regex", Kind::Normal)),
        ("work", dependency("regex", Kind::Normal)),
    ]);
    assert_eq!(
        violations(&FOREIGN, &listed),
        [Violation::Outside {
            from: "model".to_owned(),
            to: "regex".to_owned(),
            table: "crates/arch/src/table.rs",
        }],
        "`work` is a host crate, and the tooling shares the model's layer"
    );
    let tooling = foreign(&[("arch", dependency("regex", Kind::Normal))]);
    assert_eq!(violations(&FOREIGN, &tooling), []);
    let unlisted = Table {
        allows: &[],
        ..FOREIGN
    };
    assert_eq!(violations(&unlisted, &listed), []);
}

pub(super) fn unlisted_by_row(from: &str, to: &str) -> Violation {
    Violation::Unlisted {
        from: from.to_owned(),
        to: to.to_owned(),
        table: "crates/lunarlight-arch/src/table.rs",
    }
}
