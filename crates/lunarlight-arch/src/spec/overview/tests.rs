use super::*;
use crate::layout::Role;
use crate::spec::tests::numbered;

/// A crate on `part` with packages in `packages` and carried by `carried`.
fn placed(
    short: &'static str,
    part: usize,
    role: Role,
    packages: &[&'static str],
    carried: &[&'static str],
) -> Crate {
    Crate {
        name: short,
        short,
        part,
        rank: 0,
        role,
        packages: packages.to_vec(),
        carried: carried.to_vec(),
    }
}

/// `a` with a package and carried by both bindings, `b` with a package,
/// `c` Rust only with its adapter `c-x`, which has a package, `h` a host
/// crate of the second layer, and `ext` the binding.
fn crates() -> Vec<Crate> {
    vec![
        placed("a", 0, Role::Core, &["TS"], &["ext", "wasm"]),
        placed("b", 0, Role::Core, &["TS"], &[]),
        placed("c", 1, Role::Core, &[], &[]),
        placed("c-x", 1, Role::Adapter { of: "c" }, &["TS"], &[]),
        placed("h", 1, Role::Host, &[], &[]),
        placed("ext", 2, Role::Host, &[], &[]),
    ]
}

fn known(crates: &[Crate]) -> Known<'_> {
    Known {
        crates,
        labels: vec!["L0 base", "L1 top", "bindings"],
        languages: &[],
        carriers: &[],
    }
}

const OVERVIEW: Overview<u8> = Overview {
    file: "O",
    layers: "## By layer",
    rows: &[0, 1],
    languages: "## Languages",
    columns: &[
        Says {
            column: "PHP",
            words: &[("extension", "ext")],
        },
        Says {
            column: "TypeScript",
            words: &[("package", "TS"), ("module", "wasm")],
        },
    ],
};

const LAYERS: &[(usize, &str)] = &[(0, "base"), (1, "top")];

const PAGE: &str = "# Page\n## By layer\n| Layer | Components |\n|---|---|\n| base | `a` · `b` |\n| top | `c` (+ `c-x`, an adapter) · `h` |\n## Languages\n| Component | PHP | TypeScript |\n|:-|-|-|\n| `a` | extension | package, module |\n| `b` · `c-x` (its adapter) | | package |\n";

#[test]
fn the_names_of_a_cell_are_those_outside_a_parenthesis() {
    assert_eq!(named("`a` (+ `b`) · `c` (gloss) `d`"), ["a", "c", "d"]);
    assert_eq!(named("`a` (left `b` open"), ["a"]);
    assert_eq!(named("none"), Vec::<&str>::new());
}

#[test]
fn a_table_s_rows_are_its_body_without_the_line_under_its_header() {
    let lines = [
        (1, "text"),
        (2, "| A | B |"),
        (3, "|:-|--|"),
        (4, "| a | |"),
    ];
    assert_eq!(
        rows(&lines),
        Some((vec!["A", "B"], vec![(4, vec!["a", ""])]))
    );
    assert_eq!(rows(&[(1, "no table")]), None);
}

#[test]
fn a_cell_says_the_words_of_what_a_component_has_in_their_order() {
    let crates = crates();
    let [php, ts] = OVERVIEW.columns else {
        panic!("two columns")
    };
    let said: Vec<(String, String)> = crates
        .iter()
        .map(|placed| (php.of(placed), ts.of(placed)))
        .collect();
    let said: Vec<(&str, &str)> = said.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    assert_eq!(
        said,
        [
            ("extension", "package, module"),
            ("", "package"),
            ("", ""),
            ("", "package"),
            ("", ""),
            ("", "")
        ]
    );
    assert_eq!(ts.of(&placed("w", 0, Role::Core, &[], &["wasm"])), "module");
}

#[test]
fn a_page_that_names_every_component_and_says_truly_what_each_has_is_kept() {
    let crates = crates();
    assert_eq!(
        findings(&known(&crates), &OVERVIEW, LAYERS, PAGE),
        Vec::<String>::new()
    );
}

#[test]
fn a_page_without_its_tables_is_refused() {
    let crates = crates();
    assert_eq!(
        findings(
            &known(&crates),
            &OVERVIEW,
            LAYERS,
            "# Page\n## By layer\nprose\n"
        ),
        [
            "O has no table under `## By layer`",
            "O has no table under `## Languages`"
        ]
    );
}

#[test]
fn a_backend_is_described_beside_its_component_as_an_adapter_is() {
    let mut crates = crates();
    crates.push(placed("c-y", 1, Role::Backend { of: "c" }, &[], &[]));
    let lines = "| Layer | Components |\n|---|---|\n| base | `a` · `b` |\n| top | `c` (+ `c-y`) · `h` · `c-y` |\n";
    assert_eq!(
        by_layer(&known(&crates), &OVERVIEW, LAYERS, &numbered(lines)),
        ["O:4: the table names `c-y` in top, where the table of crates places no such component"]
    );
}

#[test]
fn a_table_of_layers_is_refused_for_each_crate_it_leaves_out_or_names_wrongly() {
    let crates = crates();
    let lines = "| Layer | Components |\n|---|---|\n| base | `a` · `a` · `c` |\n| base | `z` |\n| top | `c-x` · `h` |\n| side | `c` |\n|\n";
    assert_eq!(
        by_layer(&known(&crates), &OVERVIEW, LAYERS, &numbered(lines)),
        [
            "O:3: the table names `a` twice",
            "O:3: the table names `c` in base, where the table of crates places no such component",
            "O:4: the table has a row for `base` twice",
            "O:4: the table names `z` in base, where the table of crates places no such component",
            "O:5: the table names `c-x` in top, where the table of crates places no such component",
            "O:6: the row `side` is of no layer",
            "O:7: the row `` is of no layer",
            "O: the table under `## By layer` leaves `b` out of base",
            "O: the table under `## By layer` leaves `c` out of top",
        ]
    );
}

#[test]
fn a_table_of_languages_is_refused_for_each_component_it_leaves_out_or_says_wrongly() {
    let crates = crates();
    let lines = "| Component | TypeScript |\n|-|-|\n| `a` | package |\n| `a` · `h` · `z` | |\n| `c` |\n| what it is | package |\n";
    assert_eq!(
        by_language(&known(&crates), &OVERVIEW, &numbered(lines)),
        [
            "O: the table under `## Languages` has no column PHP",
            "O:3: the table says `package` under TypeScript for `a`, which is `package, module`",
            "O:4: the table names `a` twice",
            "O:4: the table says `` under TypeScript for `a`, which is `package, module`",
            "O:4: the table names `h`, which is no component of the table's",
            "O:4: the table names `z`, which is no component of the table's",
            "O:6: the row names no component",
            "O: the table under `## Languages` leaves out `b`, which is (Rust + TS)",
            "O: the table under `## Languages` leaves out `c-x`, which is (Rust + TS)",
        ]
    );
}
