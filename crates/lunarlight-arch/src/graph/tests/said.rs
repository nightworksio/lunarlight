//! What a violation says: the crates it is of, and what to do.

use super::*;

#[test]
fn each_violation_of_the_layers_names_its_crates_and_the_fix() {
    let from = || "lunarlight-a".to_owned();
    let to = || "lunarlight-b".to_owned();
    let said = [
        (
            Violation::Unplaced {
                name: from(),
                table: "crates/lunarlight-arch/src/table.rs",
            },
            "lunarlight-a is in no layer; give it a row in crates/lunarlight-arch/src/table.rs",
        ),
        (
            Violation::Stale { name: from() },
            "the table places lunarlight-a, which is not in the workspace; remove its row",
        ),
        (
            Violation::Upward {
                from: from(),
                to: to(),
            },
            "lunarlight-a depends on lunarlight-b, which is in a higher layer; move what it needs into a lower layer",
        ),
        (
            Violation::Sideways {
                from: from(),
                to: to(),
            },
            "lunarlight-a depends on lunarlight-b, which is in its own layer and at no lower rank; move what they share lower, or give lunarlight-a the rank above the one lunarlight-b has",
        ),
        (
            Violation::Adapter {
                from: from(),
                to: to(),
                kind: Kind::Normal,
                table: "crates/lunarlight-arch/src/table.rs",
            },
            "lunarlight-a is a core crate and names lunarlight-b, an adapter, as a normal dependency; take the port and let the caller hand over the adapter, or list it in the row of lunarlight-a in crates/lunarlight-arch/src/table.rs",
        ),
        (
            Violation::Host {
                from: from(),
                to: to(),
                kind: Kind::Build,
            },
            "lunarlight-a is a core crate and names lunarlight-b, a host crate, as a build-dependency; leave the host to whoever runs lunarlight-a, and take what lunarlight-a needs of it as a port",
        ),
        (
            Violation::Framework {
                from: from(),
                to: to(),
            },
            "lunarlight-a depends on lunarlight-b, a crate of the framework above it; nothing outside the framework names one of its crates, so that what is below is whole without it",
        ),
        (
            Violation::Tooling {
                from: from(),
                to: to(),
            },
            "lunarlight-a depends on lunarlight-b, and the tooling names no component its row does not list, and is named by none",
        ),
    ];
    for (violation, message) in said {
        assert_eq!(violation.to_string(), message);
    }
}

#[test]
fn each_violation_of_what_a_crate_names_says_its_crates_and_the_fix() {
    let from = || "lunarlight-a".to_owned();
    let to = || "lunarlight-b".to_owned();
    let said = [
        (
            Violation::Runtime {
                from: from(),
                what: "an async runtime",
                chain: vec![to(), "tokio".to_owned()],
            },
            "lunarlight-a is a core crate and reaches an async runtime through lunarlight-b -> tokio; move that code into a runtime adapter",
        ),
        (
            Violation::Outside {
                from: from(),
                to: to(),
                table: "crates/lunarlight-arch/src/table.rs",
            },
            "lunarlight-a names lunarlight-b, an outside crate its layer does not list; do without it, or list it for the layer in crates/lunarlight-arch/src/table.rs",
        ),
        (
            Violation::Unlisted {
                from: from(),
                to: to(),
                table: "crates/lunarlight-arch/src/table.rs",
            },
            "lunarlight-a names lunarlight-b, an outside crate its row does not list; do without it, or list it in the row of lunarlight-a in crates/lunarlight-arch/src/table.rs",
        ),
        (
            Violation::Refused {
                from: from(),
                to: to(),
                what: "an HTTP client",
            },
            "lunarlight-a names lunarlight-b, an HTTP client, which no crate names but as a dev-dependency; reach it through the crate that wraps it",
        ),
        (
            Violation::Shipped {
                from: from(),
                to: to(),
                kind: Kind::Build,
            },
            "lunarlight-a names lunarlight-b as a build-dependency; it is only ever a dev-dependency",
        ),
        (
            Violation::Required {
                from: from(),
                to: to(),
            },
            "lunarlight-a names lunarlight-b as a required dependency; put it behind a feature that is off by default",
        ),
        (
            Violation::Publishable { name: from() },
            "lunarlight-a could be published, and no crate of the workspace may be; set `publish = false`",
        ),
        (
            Violation::Rank {
                name: from(),
                rank: 3,
                due: 1,
                table: "crates/lunarlight-arch/src/table.rs",
            },
            "lunarlight-a is at rank 3 of its layer, and the crates of its layer it names put it at rank 1; write `rank: 1` in the row of lunarlight-a in crates/lunarlight-arch/src/table.rs",
        ),
    ];
    for (violation, message) in said {
        assert_eq!(violation.to_string(), message);
    }
}
