use std::collections::BTreeMap;

use super::*;
use crate::layout::Row;
use crate::workspace::Package;

const LANGUAGES: &[Language] = &[
    Language {
        word: "Go",
        column: "Go",
        directory: "go",
        manifest: "go.mod",
    },
    Language {
        word: "TS",
        column: "TypeScript",
        directory: "ts",
        manifest: "package.json",
    },
];

const CARRIERS: &[Binding] = &[
    Binding {
        name: "pre-ext",
        word: "ext",
        column: "`ext`",
    },
    Binding {
        name: "pre-wasm",
        word: "wasm",
        column: "wasm",
    },
];

/// A crate on `part` with packages in `packages` and carried by `carried`.
fn placed(
    name: &'static str,
    part: usize,
    role: Role,
    packages: &[&'static str],
    carried: &[&'static str],
) -> Crate {
    Crate {
        name,
        short: name.strip_prefix("pre-").unwrap_or(name),
        part,
        rank: 0,
        role,
        packages: packages.to_vec(),
        carried: carried.to_vec(),
    }
}

/// Two layers and the bindings: `a` with every twin and binding, `b` with a
/// Go package, `c` Rust only with its adapter `c-x`, two backends of `c`
/// and the binding `ext`.
fn crates() -> Vec<Crate> {
    vec![
        placed("pre-a", 0, Role::Core, &["Go", "TS"], &["ext", "wasm"]),
        placed("pre-b", 0, Role::Core, &["Go"], &[]),
        placed("pre-c", 1, Role::Core, &[], &[]),
        placed("pre-c-x", 1, Role::Adapter { of: "pre-c" }, &[], &[]),
        placed("pre-c-one", 1, Role::Adapter { of: "pre-c" }, &[], &[]),
        placed("pre-c-two", 1, Role::Adapter { of: "pre-c" }, &[], &[]),
        placed("pre-ext", 2, Role::Host, &[], &[]),
    ]
}

fn known(crates: &[Crate]) -> Known<'_> {
    Known {
        crates,
        labels: vec!["L0 base", "L1 top", "bindings"],
        languages: LANGUAGES,
        carriers: CARRIERS,
    }
}

/// `text` as the numbered lines of a section, which the tests of each
/// page's own rules read too.
pub(super) fn numbered(text: &str) -> Vec<(usize, &str)> {
    text.lines()
        .enumerate()
        .map(|(at, line)| (at + 1, line))
        .collect()
}

const DIAGRAM: &str =
    "```\nL0 base   a · b\nL1 top    c (+ c-x, c-<backend>)\nbindings  ext (a gloss)\n```\n";

const TABLE_TEXT: &str = "| Component | Go | TypeScript | `ext` | wasm | Why |\n|---|---|---|---|---|---|\n| `a` | package | package | yes, with more | yes | It is. |\n| `b` | package | no | no | no | It is. |\n| every other component | no | no | no | no | Rust only. |\n";

#[test]
fn what_a_heading_says_of_a_crate_is_its_languages_and_its_bindings() {
    let crates = crates();
    let said: Vec<String> = crates.iter().map(Crate::said).collect();
    assert_eq!(
        said,
        [
            "Rust + Go + TS, ext + wasm",
            "Rust + Go",
            "Rust only",
            "Rust only",
            "Rust only",
            "Rust only",
            "Rust only"
        ]
    );
    assert_eq!(
        placed("z", 0, Role::Core, &[], &["ext"]).said(),
        "Rust, ext"
    );
    let roles: Vec<bool> = crates.iter().map(Crate::component).collect();
    assert_eq!(roles, [true, true, true, true, true, true, false]);
    assert!(!placed("z", 0, Role::Tooling, &[], &[]).component());
}

#[test]
fn a_section_runs_to_the_next_heading_of_its_level_or_a_higher_one() {
    let text = "# Top\n### 2.2 Here\none\n#### Inside\ntwo\n### 2.3 Next\nthree\n";
    assert_eq!(
        section(text, "### 2.2 "),
        [(3, "one"), (4, "#### Inside"), (5, "two")]
    );
    assert_eq!(section(text, "### 2.3 "), [(7, "three")]);
    assert_eq!(section("### 2.2 A\na\n## B\nb\n", "### 2.2"), [(2, "a")]);
    assert_eq!(section(text, "### 9"), []);
}

#[test]
fn a_section_is_opened_by_its_own_heading_and_not_one_that_starts_with_it() {
    let text = "### 2.20 Later\nlater\n### 2.2 Here\nhere\n### 2.3\nthree\n";
    assert_eq!(section(text, "### 2.2"), [(4, "here")]);
    assert_eq!(section(text, "### 2.2 "), [(4, "here")]);
    assert_eq!(
        section(text, "### 2.3 "),
        [(6, "three")],
        "a heading with no title"
    );
    assert_eq!(section("### 2.20 Later\nlater\n", "### 2.2 "), []);
    assert_eq!(section("### 2.2x\nx\n", "### 2.2"), []);
}

#[test]
fn a_diagram_s_line_lists_its_names_and_the_adapters_in_a_plus() {
    assert_eq!(listed("  a · b"), ["a", "b"]);
    assert_eq!(listed("c (+ c-x, c-y) d"), ["c", "c-x", "c-y", "d"]);
    assert_eq!(listed("php (ext-thing) · wasm (@x/y)"), ["php", "wasm"]);
    assert_eq!(listed("a (+ b"), ["a", "b"], "a parenthesis left open");
    assert_eq!(listed("a (gloss"), ["a"]);
    assert_eq!(listed("   "), Vec::<&str>::new());
    assert_eq!(spans("`a` and `b` (+ `c`)"), ["a", "b", "c"]);
    assert_eq!(spans("none"), Vec::<&str>::new());
}

#[test]
fn a_diagram_that_names_every_crate_of_each_line_is_kept() {
    let crates = crates();
    assert_eq!(
        diagram(&known(&crates), "S", &numbered(DIAGRAM), "### 2.2 "),
        Vec::<String>::new()
    );
}

#[test]
fn a_diagram_is_refused_for_each_crate_it_leaves_out_or_names_wrongly() {
    let crates = crates();
    let text = "Before.\n```\nL0 base   a · a · d\n          c\nL1 top    z-<gone>\nL9 none   x\n```\nL1 top b\n";
    assert_eq!(
        diagram(&known(&crates), "S", &numbered(text), "### 2.2 "),
        [
            "S:6: the diagram's line is of no layer",
            "S:3: the diagram names `a` twice",
            "S:3: the diagram names `d` in L0 base, where the table places no such crate",
            "S:4: the diagram names `c` in L0 base, where the table places no such crate",
            "S: the diagram leaves `b` out of L0 base",
            "S:5: the diagram's `z-<gone>` stands for no crate of L1 top the line leaves out",
            "S: the diagram leaves `c` out of L1 top",
            "S: the diagram leaves `c-x` out of L1 top",
            "S: the diagram leaves `c-one` out of L1 top",
            "S: the diagram leaves `c-two` out of L1 top",
            "S: the diagram leaves `ext` out of bindings",
        ]
    );
    let text = "```\n  a\nL0 baseline b\nL0 base\nL1 top c c-x c-one c-two c-<backend>\nbindings ext\n```\n";
    assert_eq!(
        diagram(&known(&crates), "S", &numbered(text), "### 2.2"),
        [
            "S:2: the diagram's line is of no layer",
            "S:3: the diagram's line is of no layer",
            "S: the diagram leaves `a` out of L0 base",
            "S: the diagram leaves `b` out of L0 base",
            "S:5: the diagram's `c-<backend>` stands for no crate of L1 top the line leaves out",
        ],
        "a label is a whole word, and a line may name nothing"
    );
    let text =
        "```\nL0 base <all>\nL1 top <all> c-x c-<> -<x> c-<x>y c<x> c-<a<b>\nbindings ext\n```\n";
    let refused = |line: usize, name: &str| {
        format!(
            "S:{line}: the diagram's `{name}` is neither a crate's name nor a component's name, a `-` and a placeholder, such as `store-<backend>`"
        )
    };
    let mut expected = vec![
        refused(2, "<all>"),
        "S: the diagram leaves `a` out of L0 base".to_owned(),
        "S: the diagram leaves `b` out of L0 base".to_owned(),
    ];
    expected.extend(
        ["<all>", "c-<>", "-<x>", "c-<x>y", "c<x>", "c-<a<b>"].map(|name| refused(3, name)),
    );
    expected.extend(
        [
            "S: the diagram leaves `c` out of L1 top",
            "S: the diagram leaves `c-one` out of L1 top",
            "S: the diagram leaves `c-two` out of L1 top",
        ]
        .map(str::to_owned),
    );
    assert_eq!(
        diagram(&known(&crates), "S", &numbered(text), "### 2.2"),
        expected,
        "a placeholder is a component's name, a `-` and one `<…>` that ends it, and nothing else stands for a crate"
    );
    assert_eq!(stem("store-<backend>"), Some("store-"));
    for name in [
        "<all>",
        "store-<>",
        "-<x>",
        "store-<x>y",
        "store<x>",
        "store-<a<b>",
        "store-<a>>",
        "store",
    ] {
        assert_eq!(stem(name), None, "{name}");
    }
    assert_eq!(
        diagram(&known(&crates), "S", &numbered("no fence\n"), "### 2.2 "),
        ["S has no diagram of the layers under `### 2.2`"]
    );
}

/// The crates of [`crates`] with ranks: `b` a rank above `a`, the adapter
/// `c-x` and the backend `c-one` a rank above `c`, and `c-two` a rank
/// above them.
fn ranked() -> Vec<Crate> {
    let at = |name: &str| match name {
        "pre-b" | "pre-c-x" | "pre-c-one" => 1,
        "pre-c-two" => 2,
        _ => 0,
    };
    crates()
        .into_iter()
        .map(|placed| Crate {
            rank: at(placed.name),
            ..placed
        })
        .collect()
}

#[test]
fn a_mark_of_the_diagram_is_a_dot_and_the_digits_of_a_rank() {
    assert_eq!(mark(".0"), Some(0));
    assert_eq!(mark(".1"), Some(1));
    assert_eq!(mark(".255"), Some(255));
    for name in [
        ".256", ".", ".x", ".1x", ".+1", ".-1", "1", "a.1", "..1", ". 1",
    ] {
        assert_eq!(mark(name), None, "{name}");
    }
}

#[test]
fn a_diagram_that_names_each_crate_at_its_rank_is_kept() {
    let crates = ranked();
    let text = "```\nL0 base   a\n          .1 b\nL1 top    c\n          .1 c-x\n          c-<backend>\n          .2 c-two\nbindings  ext\n```\n";
    assert_eq!(
        diagram(&known(&crates), "S", &numbered(text), "### 2.2 "),
        Vec::<String>::new(),
        "a mark holds over the lines after it, and a layer's line starts at rank 0 again"
    );
    let text =
        "```\nL0 base .0 a .1 b\nL1 top .2 c-two .1 c-<backend> (+ c-x) .0 c\nbindings ext\n```\n";
    assert_eq!(
        diagram(&known(&crates), "S", &numbered(text), "### 2.2 "),
        Vec::<String>::new(),
        "the marks of a line come in any order, and what a `(+ …)` holds is at the line's rank"
    );
}

#[test]
fn a_diagram_is_refused_for_each_crate_it_names_at_another_rank() {
    let crates = ranked();
    let text = "```\nL0 base   a · b\nL1 top    .1 c c-x\n          .2 c-one\n          c-two\nbindings  .1 ext\n```\n";
    assert_eq!(
        diagram(&known(&crates), "S", &numbered(text), "### 2.2 "),
        [
            "S:2: the diagram names `b` at rank 0 of L0 base, where the table places it at rank 1",
            "S:3: the diagram names `c` at rank 1 of L1 top, where the table places it at rank 0",
            "S:4: the diagram names `c-one` at rank 2 of L1 top, where the table places it at rank 1",
            "S:6: the diagram names `ext` at rank 1 of bindings, where the table places it at rank 0",
        ]
    );
    // A placeholder stands for the crates of the rank it is written at.
    let text = "```\nL0 base   a .1 b\nL1 top    c c-<backend>\n          .1 c-x\n          .2 c-two c-<other>\nbindings  ext\n```\n";
    assert_eq!(
        diagram(&known(&crates), "S", &numbered(text), "### 2.2 "),
        [
            "S:3: the diagram's `c-<backend>` stands for no crate of L1 top the line leaves out",
            "S:5: the diagram's `c-<other>` stands for no crate of L1 top the line leaves out",
            "S: the diagram leaves `c-one` out of L1 top",
        ]
    );
    // What is no mark is a name.
    let text =
        "```\nL0 base   a .x .1 b\nL1 top    c .1 c-x c-<backend> .2 c-two\nbindings  ext\n```\n";
    assert_eq!(
        diagram(&known(&crates), "S", &numbered(text), "### 2.2 "),
        ["S:2: the diagram names `.x` in L0 base, where the table places no such crate"]
    );
}

#[test]
fn a_table_that_says_truly_what_each_component_has_is_kept() {
    let crates = crates();
    assert_eq!(
        bindings(&known(&crates), "S", &numbered(TABLE_TEXT), "### 2.3 "),
        Vec::<String>::new()
    );
}

#[test]
fn a_table_is_refused_for_each_cell_that_says_otherwise() {
    let crates = crates();
    let text = "| Component | Go | TypeScript | `ext` | wasm |\n|:--|--:|\n| `a` | no | package | maybe | yes |\n| `b` | package | package | no | no |\n| `a`, `c`, `zz`, `ext` | no | no | no | no |\n| rest | package | no | no | no |\n";
    assert_eq!(
        bindings(&known(&crates), "S", &numbered(text), "### 2.3 "),
        [
            "S:3: the table says `no` under Go for `a`, which is `package`",
            "S:3: the table says `maybe` under `ext` for `a`, which is `yes`",
            "S:4: the table says `package` under TypeScript for `b`, which is `no`",
            "S:5: the table says `no` under Go for `a`, which is `package`",
            "S:5: the table says `no` under TypeScript for `a`, which is `package`",
            "S:5: the table says `no` under `ext` for `a`, which is `yes`",
            "S:5: the table says `no` under wasm for `a`, which is `yes`",
            "S:5: the table names `a` twice",
            "S:5: the table names `zz`, which is no component of the table's",
            "S:5: the table names `ext`, which is no component of the table's",
            "S:6: the row of no component says `package` under Go",
        ]
    );
    let text = "| Component | Go | wasm |\n| `b` | package | no |\n| `b` |\n";
    assert_eq!(
        bindings(&known(&crates), "S", &numbered(text), "### 2.3 "),
        [
            "S: the table under `### 2.3` has no column TypeScript",
            "S: the table under `### 2.3` has no column `ext`",
            "S:3: the table says `` under Go for `b`, which is `package`",
            "S:3: the table says `` under wasm for `b`, which is `no`",
            "S:3: the table names `b` twice",
            "S: the table under `### 2.3` leaves out `a`, which is (Rust + Go + TS, ext + wasm)",
        ],
        "a short row says nothing"
    );
    assert_eq!(
        bindings(&known(&crates), "S", &numbered("no table\n"), "### 2.3"),
        ["S has no table under `### 2.3`"]
    );
}

const HEADINGS: &str =
    "# Title\n\n## L0 `pre-a` (Rust + Go + TS, ext + wasm)\n\ntext\n## L0 `pre-b`\n";

#[test]
fn headings_that_name_each_core_crate_once_and_say_truly_what_it_has_are_kept() {
    let crates = crates();
    assert_eq!(
        headings(&known(&crates), 0, &[("l0", HEADINGS)]),
        Vec::<String>::new()
    );
    let top = "## L1 `pre-c` (+ `pre-c-x`) (Rust only)\n";
    assert_eq!(
        headings(&known(&crates), 1, &[("l1", top)]),
        Vec::<String>::new()
    );
}

#[test]
fn a_heading_is_refused_for_each_crate_it_names_wrongly_or_says_wrongly_of() {
    let crates = crates();
    let text = "## L0 `pre-a` (Rust only)\n## L1 `pre-b`\n## L0 `pre-c`, `pre-a`\n## L0 nothing (an aside)\n## L0x `pre-b`\n## L0 `pre-b` (Rust + Go + TS)\n";
    assert_eq!(
        headings(&known(&crates), 0, &[("l0", text)]),
        [
            "l0:1: the heading says (Rust only) of `pre-a`, which is (Rust + Go + TS, ext + wasm)",
            "l0:2: the heading is not of L0 base",
            "l0:3: the heading names `pre-c`, which the table does not place in L0 base",
            "l0:3: the heading names `pre-a`, which line 1 names",
            "l0:4: the heading names no crate of L0 base",
            "l0:5: the heading is not of L0 base",
            "l0:6: the heading says (Rust + Go + TS) of `pre-b`, which is (Rust + Go)",
        ]
    );
    let text = "## L1 `pre-c-x`\n## L1 `pre-c-one` (Rust only)\n";
    assert_eq!(
        headings(&known(&crates), 1, &[("l1", text)]),
        [
            "l1:1: the heading names `pre-c-x` without `pre-c`, which it adapts",
            "l1:1: the heading says nothing of `pre-c-x`, which is (Rust only)",
            "l1:2: the heading names `pre-c-one` without `pre-c`, which it adapts",
            "l1: no heading names `pre-c`, which the table places in L1 top",
        ]
    );
    let mixed = "## L0 `pre-a`, `pre-z`\n## L0 `pre-b` (Rust + Go) and more\n";
    let mut crates = crates;
    crates.push(placed("pre-z", 0, Role::Core, &[], &[]));
    assert_eq!(
        headings(&known(&crates), 0, &[("l0", mixed)]),
        Vec::<String>::new(),
        "a heading of crates that differ says nothing, and an aside is no annotation"
    );
}

#[test]
fn a_backend_is_named_beside_what_it_carries_out() {
    let mut crates = crates();
    crates.push(placed(
        "pre-c-kept",
        1,
        Role::Backend { of: "pre-c" },
        &[],
        &[],
    ));
    let text = "## L1 `pre-c` (+ `pre-c-x`) (Rust only)\n## L1 `pre-c-kept` (Rust only)\n";
    assert_eq!(
        headings(&known(&crates), 1, &[("l1", text)]),
        ["l1:2: the heading names `pre-c-kept` without `pre-c`, which it adapts"]
    );
}

#[test]
fn an_adapter_of_a_lower_layer_s_crate_is_named_without_it() {
    let mut crates = crates();
    crates.push(placed(
        "pre-a-far",
        1,
        Role::Adapter { of: "pre-a" },
        &[],
        &[],
    ));
    let text = "## L1 `pre-c` (+ `pre-c-x`) (Rust only)\n## L1 `pre-a-far` (Rust only)\n";
    assert_eq!(
        headings(&known(&crates), 1, &[("l1", text)]),
        Vec::<String>::new(),
        "`pre-a` is on another part, which this heading cannot name"
    );
}

#[test]
fn a_layer_s_headings_may_run_across_its_files() {
    let crates = crates();
    let first = "## L0 `pre-a` (Rust + Go + TS, ext + wasm)\n";
    let second = "## L0 `pre-b`\n## L0 `pre-a`\n";
    assert_eq!(
        headings(&known(&crates), 0, &[("l0", first), ("l0-more", second)]),
        ["l0-more:2: the heading names `pre-a`, which l0:1 names"]
    );
    assert_eq!(
        headings(&known(&crates), 0, &[("l0", first), ("l0-more", "")]),
        ["l0 or l0-more: no heading names `pre-b`, which the table places in L0 base"]
    );
}

/// A tree on disk with a specification, its layer files and packages.
struct Tree {
    root: lunarlight_testkit::Scratch,
}

impl Tree {
    fn new(name: &str) -> Self {
        let root = lunarlight_testkit::Scratch::new(&format!("lunarlight-arch-spec-{name}"))
            .expect("a directory for the tree");
        Self { root }
    }

    fn write(&self, path: &str, contents: &str) {
        self.root
            .write(path, contents)
            .expect("the file is written");
    }

    fn workspace(&self) -> Workspace {
        let package = |name: &str, features: &[&str]| Package {
            name: name.to_owned(),
            dependencies: Vec::new(),
            reaches: BTreeMap::new(),
            directory: self.root.join(name),
            workspace: self.root.to_path_buf(),
            roots: Vec::new(),
            library: None,
            own_clippy_config: false,
            features: features
                .iter()
                .map(|feature| ((*feature).to_owned(), Vec::new()))
                .collect(),
            publishable: false,
        };
        Workspace {
            root: self.root.to_path_buf(),
            packages: vec![package("pre-a", &[]), package("pre-ext", &["a", "default"])],
        }
    }
}

const ROWS: &[Row<u8>] = &[
    Row::new("pre-a", 0, Role::Core),
    Row {
        rank: 1,
        ..Row::new("pre-b", 0, Role::Core)
    },
    Row::new("pre-ext", 2, Role::Host),
    Row::new("pre-wasm", 2, Role::Host),
    Row::new("tool", 9, Role::Tooling),
];

const TABLE: Table<u8> = Table {
    rows: ROWS,
    workspaces: &[],
    file: "table.rs",
    prefix: "pre-",
    runtimes: &[],
    allows: &[],
    framework: &[],
    refused: &[],
    dev_only: &[],
    runs_fakes: &[],
    tested_with: &[],
    optional_only: &[],
    unpublished: false,
    crate_only: &[],
    passed_over: &[],
};

const SPEC: Spec<u8> = Spec {
    file: "SPEC.md",
    diagram: "### 2.2 ",
    bindings: "### 2.3 ",
    parts: &[
        Part {
            layer: 0,
            label: "L0 base",
            files: &["l0.md"],
        },
        Part {
            layer: 2,
            label: "bindings",
            files: &[],
        },
    ],
    languages: LANGUAGES,
    carriers: &[CARRIERS[0]],
    overview: None,
};

#[test]
fn the_specification_is_read_from_the_tree_and_judged_whole() {
    let tree = Tree::new("whole");
    tree.write(
        "SPEC.md",
        "## 2\n### 2.2 Layers\n```\nL0 base a .1 b\nbindings ext · wasm\n```\n### 2.3 Bindings\n| Component | Go | TypeScript | `ext` |\n|-|-|-|-|\n| `a` | package | no | yes |\n",
    );
    tree.write(
        "l0.md",
        "## L0 `pre-a` (Rust + Go, ext)\n## L0 `pre-b` (Rust only)\n",
    );
    tree.write("go/a/go.mod", "{}");
    tree.write("ts/b/README.md", "not a package");
    let workspace = tree.workspace();
    assert_eq!(
        findings(&TABLE, &SPEC, &workspace).expect("the tree is read"),
        Vec::<String>::new()
    );
    tree.write("ts/b/package.json", "{}");
    assert_eq!(
        findings(&TABLE, &SPEC, &workspace).expect("the tree is read"),
        [
            "SPEC.md: the table under `### 2.3` leaves out `b`, which is (Rust + TS)",
            "l0.md:2: the heading says (Rust only) of `pre-b`, which is (Rust + TS)",
        ]
    );
    std::fs::remove_file(tree.root.join("l0.md")).expect("the file is there");
    let error = findings(&TABLE, &SPEC, &workspace).expect_err("a layer's file is missing");
    assert!(
        error.to_string().contains("l0.md could not be read"),
        "{error}"
    );
    std::fs::remove_file(tree.root.join("SPEC.md")).expect("the file is there");
    let error = findings(&TABLE, &SPEC, &workspace).expect_err("the specification is missing");
    assert!(
        error.to_string().contains("SPEC.md could not be read"),
        "{error}"
    );
}

const OVERVIEWED: Spec<u8> = Spec {
    overview: Some(Overview {
        file: "components.md",
        layers: "## By layer",
        rows: &[0, 2, 7],
        languages: "## Languages",
        columns: &[Says {
            column: "Go",
            words: &[("package", "Go")],
        }],
    }),
    ..SPEC
};

#[test]
fn the_page_that_sums_the_components_up_is_read_from_the_tree_with_its_layers() {
    let tree = Tree::new("overview");
    tree.write(
        "SPEC.md",
        "### 2.2 Layers\n```\nL0 base a .1 b\nbindings ext · wasm\n```\n### 2.3 Bindings\n| Component | Go | TypeScript | `ext` |\n|-|-|-|-|\n| `a` | package | no | yes |\n",
    );
    tree.write(
        "l0.md",
        "## L0 `pre-a` (Rust + Go, ext)\n## L0 `pre-b` (Rust only)\n",
    );
    tree.write("go/a/go.mod", "{}");
    tree.write(
        "components.md",
        "## By layer\n| Layer | Components |\n|-|-|\n| base | `a` |\n| bindings | `ext` · `wasm` |\n## Languages\n| Component | Go |\n|-|-|\n| `a` | package |\n",
    );
    let workspace = tree.workspace();
    assert_eq!(
        findings(&TABLE, &OVERVIEWED, &workspace).expect("the tree is read"),
        ["components.md: the table under `## By layer` leaves `b` out of base"],
        "a layer is named by its label's last word, and one the specification has no part of has no row"
    );
    std::fs::remove_file(tree.root.join("components.md")).expect("the file is there");
    let error = findings(&TABLE, &OVERVIEWED, &workspace).expect_err("the page is missing");
    assert!(
        error
            .to_string()
            .contains("components.md could not be read"),
        "{error}"
    );
}
