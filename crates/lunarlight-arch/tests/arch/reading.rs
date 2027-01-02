//! The rules read a workspace from disk as they would read this one: a
//! small workspace is written to a directory of its own, each rule is asked
//! about it, and the directory is removed.

use std::fs;
use std::path::Path;

use lunarlight_arch::table::TABLE;
use lunarlight_arch::workspace::Kind;
use lunarlight_arch::{
    Edges, Reach, ReadError, Role, Row, Table, Workspace, graph, manifests, source, vectors,
    versions, workspace,
};

/// A directory of this test's own, removed when the test ends however it
/// ends.
struct Scratch(lunarlight_testkit::Scratch);

impl Scratch {
    fn new(name: &str) -> Self {
        Self(
            lunarlight_testkit::Scratch::new(&format!("lunarlight-arch-{name}"))
                .expect("the directory is made"),
        )
    }

    fn write(&self, path: &str, contents: &str) {
        self.0.write(path, contents).expect("the file is written");
    }

    fn member(&self, name: &str, rest: &str) {
        self.write(
            &format!("crates/{name}/Cargo.toml"),
            &format!(
                "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n{rest}"
            ),
        );
    }

    /// Writes the lockfile, which `Workspace::read` will not.
    fn lock(&self) {
        cargo_metadata::MetadataCommand::new()
            .manifest_path(self.0.join("Cargo.toml"))
            .other_options(vec!["--offline".to_owned()])
            .exec()
            .expect("cargo resolves a workspace of paths without the network");
    }
}

const WORKSPACE: &str = "[workspace]\nresolver = \"3\"\nmembers = [\"crates/*\"]\n";
const LINTS: &str = "[lints]\nworkspace = true\n";
const ROOT: &str = "//! A crate.\n\n#![forbid(unsafe_code)]\n";

fn package<'a>(workspace: &'a Workspace, name: &str) -> &'a lunarlight_arch::workspace::Package {
    workspace
        .packages
        .iter()
        .find(|package| package.name == name)
        .expect("the crate is a member")
}

#[test]
fn a_workspace_is_read_with_each_kind_of_dependency_and_what_it_reaches() {
    let scratch = Scratch::new("kinds");
    scratch.write("Cargo.toml", WORKSPACE);
    scratch.member(
        "app",
        "[dependencies]\nlib = { path = \"../lib\" }\ndeep = { path = \"../deep\", optional = true }\n\n[dev-dependencies]\ntested = { path = \"../tested\" }\n\n[build-dependencies]\nbuilder = { path = \"../builder\" }\n",
    );
    scratch.write("crates/app/src/lib.rs", ROOT);
    scratch.write("crates/app/build.rs", "fn main() {}\n");
    scratch.member(
        "lib",
        "publish = [\"elsewhere\"]\n\n[dependencies]\ndeep = { path = \"../deep\" }\n",
    );
    scratch.write("crates/lib/src/lib.rs", ROOT);
    for name in ["deep", "tested", "builder"] {
        let rest = if name == "tested" {
            "publish = false\n"
        } else {
            ""
        };
        scratch.member(name, rest);
        scratch.write(&format!("crates/{name}/src/lib.rs"), ROOT);
    }
    scratch.write("crates/deep/clippy.toml", "");
    scratch.lock();

    let workspace = Workspace::read(&scratch.0).expect("the workspace is read");
    assert_eq!(workspace.root, scratch.0.path());
    let app = package(&workspace, "app");
    let declared: Vec<(&str, Kind, bool)> = app
        .dependencies
        .iter()
        .map(|dependency| {
            (
                dependency.name.as_str(),
                dependency.kind,
                dependency.optional,
            )
        })
        .collect();
    assert_eq!(declared.len(), 4);
    assert!(declared.contains(&("lib", Kind::Normal, false)));
    assert!(declared.contains(&("deep", Kind::Normal, true)));
    assert!(declared.contains(&("tested", Kind::Dev, false)));
    assert!(declared.contains(&("builder", Kind::Build, false)));
    assert_eq!(
        app.reaches.get("deep").map(Vec::as_slice),
        Some(["lib".to_owned(), "deep".to_owned()].as_slice()),
        "the chain says which dependency leads there"
    );
    assert!(!app.reaches.contains_key("tested"));
    assert!(!app.reaches.contains_key("builder"));
    assert_eq!(
        app.roots,
        [scratch.0.join("crates/app/src/lib.rs")],
        "a build script is not code the crate ships"
    );
    assert!(package(&workspace, "deep").own_clippy_config);
    assert!(!app.own_clippy_config);
    assert!(app.publishable, "no list of registries is every registry");
    assert!(package(&workspace, "lib").publishable);
    assert!(!package(&workspace, "tested").publishable);
}

/// A table whose one core crate, `model`, may reach no `runtime`, which
/// `shared` turns on for whoever asks.
const RUNTIMES: Table<u8> = Table {
    rows: &[
        Row::new("runtime", 0, Role::Host),
        Row::new("shared", 1, Role::Host),
        Row::new("model", 2, Role::Core),
        Row::new("binary", 3, Role::Host),
    ],
    runtimes: &[Reach {
        name: "runtime",
        what: "an async runtime",
    }],
    ..listing(&[])
};

#[test]
fn a_crate_built_alone_reaches_only_what_its_own_manifest_turns_on() {
    let scratch = Scratch::new("alone");
    scratch.write("Cargo.toml", WORKSPACE);
    scratch.member(
        "model",
        "[dependencies]\nshared = { path = \"../shared\" }\n",
    );
    scratch.member(
        "binary",
        "[dependencies]\nshared = { path = \"../shared\", features = [\"run\"] }\n",
    );
    scratch.member(
        "shared",
        "[dependencies]\nruntime = { path = \"../runtime\", optional = true }\n\n[features]\nrun = [\"dep:runtime\"]\n",
    );
    scratch.member("runtime", "");
    for name in ["model", "binary", "shared", "runtime"] {
        scratch.write(&format!("crates/{name}/src/lib.rs"), ROOT);
    }
    scratch.lock();

    let union = Workspace::read(&scratch.0).expect("the workspace is read");
    let alone = union.clone().alone().expect("each crate is read alone");
    let chain = |workspace: &Workspace, name: &str| {
        package(workspace, name).reaches.get("runtime").cloned()
    };
    assert_eq!(
        chain(&union, "model"),
        Some(vec!["shared".to_owned(), "runtime".to_owned()]),
        "in the union, the binary's feature is on for the core crate too"
    );
    assert_eq!(
        chain(&alone, "model"),
        None,
        "alone, the core crate asks for none"
    );
    assert_eq!(
        chain(&alone, "binary"),
        Some(vec!["shared".to_owned(), "runtime".to_owned()])
    );
    let runtimes = |workspace: &Workspace| -> Vec<String> {
        graph::violations(&RUNTIMES, workspace)
            .iter()
            .filter(|found| matches!(found, graph::Violation::Runtime { .. }))
            .map(ToString::to_string)
            .collect()
    };
    assert_eq!(
        runtimes(&union),
        [
            "model is a core crate and reaches an async runtime through shared -> runtime; move that code into a runtime adapter"
        ]
    );
    assert_eq!(runtimes(&alone), Vec::<String>::new());

    scratch.member(
        "binary",
        "[dependencies]\nshared = { path = \"../shared\" }\nruntime = { path = \"../runtime\" }\n",
    );
    let error = union
        .alone()
        .expect_err("the lockfile does not name what the manifest does");
    assert!(
        matches!(error, ReadError::Tree { ref package, .. } if package == "binary"),
        "{error}"
    );
    assert!(
        error
            .to_string()
            .starts_with("cargo tree did not answer for binary: "),
        "{error}"
    );
}

#[test]
fn a_crate_built_alone_reaches_what_a_build_script_runs_only_through_build_edges() {
    let scratch = Scratch::new("built");
    scratch.write("Cargo.toml", WORKSPACE);
    scratch.member(
        "model",
        "[dependencies]\nshared = { path = \"../shared\" }\n\n[build-dependencies]\ngenerator = { path = \"../generator\" }\n",
    );
    scratch.member(
        "shared",
        "[build-dependencies]\nruntime = { path = \"../runtime\" }\n",
    );
    scratch.member("generator", "");
    scratch.member("runtime", "");
    for name in ["model", "shared", "generator", "runtime"] {
        scratch.write(&format!("crates/{name}/src/lib.rs"), ROOT);
    }
    for name in ["model", "shared"] {
        scratch.write(&format!("crates/{name}/build.rs"), "fn main() {}\n");
    }
    scratch.lock();

    let union = Workspace::read(&scratch.0).expect("the workspace is read");
    let reached = |workspace: &Workspace| -> Vec<(String, Vec<String>)> {
        package(workspace, "model")
            .reaches
            .clone()
            .into_iter()
            .collect()
    };
    let shared = ("shared".to_owned(), vec!["shared".to_owned()]);
    assert_eq!(reached(&union), std::slice::from_ref(&shared));
    let normal = union.clone().alone().expect("each crate is read alone");
    assert_eq!(reached(&normal), std::slice::from_ref(&shared));
    assert_eq!(
        normal,
        union
            .clone()
            .alone_through(Edges::default())
            .expect("each crate is read alone"),
        "the edges a crate is read through by default are its normal ones"
    );
    let built = union
        .alone_through(Edges::NormalAndBuild)
        .expect("each crate is read alone, with its builds");
    assert_eq!(
        reached(&built),
        [
            ("generator".to_owned(), vec!["generator".to_owned()]),
            (
                "runtime".to_owned(),
                vec!["shared".to_owned(), "runtime".to_owned()]
            ),
            shared,
        ]
    );
    assert_eq!(
        package(&built, "shared").reaches.keys().collect::<Vec<_>>(),
        ["runtime"]
    );
}

#[test]
fn a_workspace_without_its_lockfile_is_not_read() {
    let scratch = Scratch::new("unlocked");
    scratch.write("Cargo.toml", WORKSPACE);
    scratch.member("lib", "");
    scratch.write("crates/lib/src/lib.rs", ROOT);
    let error = Workspace::read(&scratch.0).expect_err("there is no lockfile to judge");
    assert!(matches!(error, ReadError::Metadata(_)));
    assert!(
        error
            .to_string()
            .starts_with("cargo metadata did not answer: ")
    );
}

#[test]
fn every_source_of_a_workspace_on_disk_is_judged() {
    let scratch = Scratch::new("sources");
    scratch.write(
        "Cargo.toml",
        &format!("{WORKSPACE}\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n"),
    );
    // Takes the lints and forbids `unsafe`. One file is test code by its
    // own first line, and one by the file that declares it.
    scratch.member("kept", LINTS);
    scratch.write(
        "crates/kept/src/lib.rs",
        &format!("{ROOT}mod only;\n#[cfg(test)]\nmod tests;\nmod deep;\n"),
    );
    scratch.write(
        "crates/kept/src/only.rs",
        "#![cfg(test)]\nfn a() { Some(1).unwrap(); }\n",
    );
    scratch.write(
        "crates/kept/src/only/inner.rs",
        "fn b() { Some(1).unwrap(); }\n",
    );
    scratch.write("crates/kept/src/tests.rs", "fn c() { Some(1).unwrap(); }\n");
    scratch.write(
        "crates/kept/src/deep/mod.rs",
        "fn d() { Some(1).unwrap(); }\n",
    );
    scratch.write("crates/kept/src/notes.txt", "Some(1).unwrap();\n");
    // Takes no lints, and its root does not forbid `unsafe`.
    scratch.member("loose", "");
    scratch.write("crates/loose/src/lib.rs", "//! A crate.\n");
    // Has no `src/` at all.
    scratch.member("flat", &format!("[lib]\npath = \"lib.rs\"\n\n{LINTS}"));
    scratch.write("crates/flat/lib.rs", ROOT);
    scratch.lock();

    let workspace = Workspace::read(&scratch.0).expect("the workspace is read");
    let found: Vec<String> = source::findings(&TABLE, &workspace)
        .expect("every source is read")
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        found,
        [
            "crates/kept/src/deep/mod.rs:1: `unwrap(` outside #[cfg(test)]; answer an error value instead",
            "crates/loose/Cargo.toml:1: does not take the workspace's lints; add `[lints]` with `workspace = true`",
            "crates/loose/src/lib.rs:1: is a crate root without `#![forbid(unsafe_code)]`",
        ]
    );
}

/// `serde_json`'s readers are found in a crate of the kit's shipped code
/// alone, a crate listed with its reason may hold them, and one listed that
/// holds none, or that is no crate of the kit, is to come off the list. The
/// rule of `findings` says nothing of them.
#[test]
fn a_crate_of_the_kit_reads_json_past_json_only_where_it_is_listed() {
    let scratch = Scratch::new("strangers");
    scratch.write(
        "Cargo.toml",
        &format!("{WORKSPACE}\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n"),
    );
    let reads = "pub fn a(b: &str) -> bool {\n    serde_json::from_str::<u8>(b).is_ok()\n}\n";
    for name in ["idle", "listed", "outside", "reader"] {
        scratch.member(name, LINTS);
    }
    scratch.write("crates/reader/src/lib.rs", &format!("{ROOT}{reads}"));
    scratch.write("crates/listed/src/lib.rs", &format!("{ROOT}{reads}"));
    scratch.write("crates/outside/src/lib.rs", &format!("{ROOT}{reads}"));
    // It reads in its tests alone.
    scratch.write(
        "crates/idle/src/lib.rs",
        &format!("{ROOT}#[cfg(test)]\nmod tests;\n"),
    );
    scratch.write("crates/idle/src/tests.rs", reads);
    scratch.lock();

    let workspace = Workspace::read(&scratch.0).expect("the workspace is read");
    let listed = |name| source::ReadsPastJson {
        name,
        why: "a reason",
    };
    let found: Vec<String> = source::strangers(
        &workspace,
        &["idle", "listed", "missing", "reader"],
        &[
            listed("listed"),
            listed("missing"),
            listed("idle"),
            listed("gone"),
            listed("outside"),
        ],
    )
    .expect("every source is read")
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        found,
        [
            "crates/idle/Cargo.toml:1: is listed as reading JSON with `serde_json` itself, and reads none so; take `idle` off the list",
            "crates/reader/src/lib.rs:5: `serde_json::from_str` reads JSON past `json`'s reader of a stranger's text, which keeps one of two members with one key; read it with `lunarlight_json::strict::unique`",
            "missing:1: is listed as reading JSON with `serde_json` itself, and is no crate of the kit; take it off the list",
            "gone:1: is listed as reading JSON with `serde_json` itself, and is no crate of the kit; take it off the list",
            "outside:1: is listed as reading JSON with `serde_json` itself, and is no crate of the kit; take it off the list",
        ]
    );
    let other: Vec<String> = source::findings(&TABLE, &workspace)
        .expect("every source is read")
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(other, Vec::<String>::new());
}

/// A table that places nothing, and lists the workspaces below the root's.
const fn listing(workspaces: &'static [&'static str]) -> Table<u8> {
    Table {
        rows: &[],
        workspaces,
        file: "table.rs",
        prefix: "",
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
    }
}

/// A workspace of one crate in `directory`, which names `lib` of the root's.
fn beside(scratch: &Scratch, directory: &str, name: &str, table: &str) {
    scratch.write(
        &format!("{directory}/Cargo.toml"),
        &format!(
            "[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[dependencies]\nlib = {{ path = \"../../crates/lib\" }}\n\n[workspace]\n{table}"
        ),
    );
    scratch.write(&format!("{directory}/src/lib.rs"), ROOT);
}

#[test]
fn the_crates_of_every_listed_workspace_are_read_beside_the_root_s() {
    let scratch = Scratch::new("beside");
    scratch.write("Cargo.toml", WORKSPACE);
    scratch.write("clippy.toml", "");
    scratch.member("lib", "");
    scratch.write("crates/lib/src/lib.rs", ROOT);
    scratch.lock();
    beside(&scratch, "apart/locked", "locked", "");
    cargo_metadata::MetadataCommand::new()
        .manifest_path(scratch.0.join("apart/locked/Cargo.toml"))
        .other_options(vec!["--offline".to_owned()])
        .exec()
        .expect("cargo resolves a workspace of paths without the network");
    beside(&scratch, "apart/unlocked", "unlocked", "");
    beside(
        &scratch,
        "apart/tabled",
        "tabled",
        "\n[workspace.dependencies] # Its own.\n",
    );

    let table = listing(&["apart/locked", "apart/unlocked", "apart/tabled"]);
    let workspace = Workspace::read_every(&scratch.0, &table).expect("each one is read");
    let names: Vec<&str> = workspace
        .packages
        .iter()
        .map(|package| package.name.as_str())
        .collect();
    assert_eq!(names, ["lib", "locked", "unlocked", "tabled"]);
    assert_eq!(package(&workspace, "lib").workspace, scratch.0.path());
    let locked = package(&workspace, "locked");
    assert_eq!(locked.workspace, scratch.0.join("apart/locked"));
    assert_eq!(workspace.label(&locked.directory), "apart/locked");
    assert!(locked.reaches.contains_key("lib"));
    assert!(
        package(&workspace, "unlocked").reaches.is_empty(),
        "a workspace with no lockfile is read without its graph"
    );

    let found: Vec<String> = manifests::findings(&table, &workspace)
        .expect("every manifest is read")
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        found,
        [
            "apart/unlocked/Cargo.toml:1: is a workspace with no Cargo.lock, so what its crates reach is not judged; commit its lockfile",
            "apart/tabled/Cargo.toml:1: is a workspace with no Cargo.lock, so what its crates reach is not judged; commit its lockfile",
            "apart/tabled/Cargo.toml:7: declares lib on its own; declare it in [workspace.dependencies] of its workspace's Cargo.toml and name it here with `workspace = true`",
        ],
        "a workspace with no table of dependencies is one manifest, which is its table"
    );

    let only_root = Workspace::read_every(&scratch.0, &listing(&[])).expect("the root is read");
    assert_eq!(only_root.packages.len(), 1);
    let error = Workspace::read_every(&scratch.0, &listing(&["apart/nowhere"]))
        .expect_err("there is no manifest to read");
    assert!(matches!(error, ReadError::Metadata(_)));
}

#[test]
fn a_listed_workspace_whose_lockfile_is_behind_is_not_read() {
    let scratch = Scratch::new("behind");
    scratch.write("Cargo.toml", WORKSPACE);
    scratch.member("lib", "");
    scratch.write("crates/lib/src/lib.rs", ROOT);
    scratch.lock();
    beside(&scratch, "apart/stale", "stale", "");
    scratch.write("apart/stale/Cargo.lock", "version = 4\n");
    let error = Workspace::read_every(&scratch.0, &listing(&["apart/stale"]))
        .expect_err("the lockfile does not name what the manifest does");
    assert!(matches!(error, ReadError::Metadata(_)));
}

#[test]
fn a_workspace_on_disk_that_the_table_does_not_list_is_named() {
    let scratch = Scratch::new("unlisted");
    scratch.write("Cargo.toml", WORKSPACE);
    scratch.member("lib", "");
    for directory in [
        "fuzz",
        "deep/down/probe",
        "target/package/copy",
        "packages/node_modules/dep",
        "packages/vendor/dep",
        ".hidden/tool",
        "fuzz/target/copy",
    ] {
        scratch.write(
            &format!("{directory}/Cargo.toml"),
            "[package]\nname = \"a\"\n\n[workspace]\n",
        );
    }
    scratch.write("notes/Cargo.toml", "[package]\nname = \"no-workspace\"\n");

    let table = listing(&["fuzz", "deep/down/probe"]);
    assert_eq!(
        workspace::unlisted(&table, &scratch.0).expect("the tree is read"),
        Vec::<String>::new(),
        "what a build writes and what a package manager fetches is not looked in"
    );
    let table = listing(&["fuzz", "gone"]);
    assert_eq!(
        workspace::unlisted(&table, &scratch.0).expect("the tree is read"),
        [
            "deep/down/probe/Cargo.toml is a workspace of its own that no rule reads; list `deep/down/probe` in the workspaces of table.rs, with rows for its crates",
            "table.rs lists the workspace `gone`, which holds no manifest with a `[workspace]` table; remove it from the list",
        ]
    );
    let error = workspace::unlisted(&table, &scratch.0.join("nowhere"))
        .expect_err("there is no directory to read");
    assert!(error.to_string().starts_with(&format!(
        "{} could not be read: ",
        scratch.0.join("nowhere").display()
    )));
    // A manifest that is not UTF-8 cannot be read for its tables.
    let manifest = scratch.0.join("broken/Cargo.toml");
    scratch.write("broken/Cargo.toml", "");
    fs::write(&manifest, [0xff, 0xfe]).expect("the file is written");
    let error = workspace::unlisted(&table, &scratch.0).expect_err("the manifest is not text");
    assert!(
        error
            .to_string()
            .starts_with(&format!("{} could not be read: ", manifest.display()))
    );
}

#[test]
fn a_file_a_row_lists_may_stop_the_process_and_one_it_lists_must() {
    let scratch = Scratch::new("stopping");
    scratch.write(
        "Cargo.toml",
        &format!("{WORKSPACE}\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n"),
    );
    // The real table lets one file of Moth stop the process, and no other.
    scratch.member("lunarlight-moth", LINTS);
    scratch.write(
        "crates/lunarlight-moth/src/lib.rs",
        &format!("{ROOT}mod conformance;\npub fn run() {{ assert!(true); }}\n"),
    );
    scratch.write(
        "crates/lunarlight-moth/src/conformance.rs",
        "mod panicking;\n",
    );
    scratch.write(
        "crates/lunarlight-moth/src/conformance/panicking.rs",
        "pub fn panicking(holds: bool) { assert!(holds, \"asked\"); }\n",
    );
    // The PHP extension's row lists a file this one does not have.
    scratch.member("lunarlight-php", "");
    scratch.write("crates/lunarlight-php/src/lib.rs", "//! A crate.\n");
    scratch.lock();

    let workspace = Workspace::read(&scratch.0).expect("the workspace is read");
    let found: Vec<String> = source::findings(&TABLE, &workspace)
        .expect("every source is read")
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        found,
        [
            "crates/lunarlight-moth/src/lib.rs:5: `assert!` outside #[cfg(test)]; answer an error value instead",
            "crates/lunarlight-php/src/fault/entries.rs:1: stops nothing, and its crate's row lets it stop the process; take it out of `stops_in` in crates/lunarlight-arch/src/table.rs",
        ]
    );
}

#[test]
fn a_fuzz_harness_keeps_every_source_rule_but_the_ban_on_stopping() {
    let scratch = Scratch::new("harness");
    scratch.write(
        "Cargo.toml",
        &format!("{WORKSPACE}\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\n"),
    );
    // The real table lets this crate, and no other, stop the process. It
    // takes no lints, and its targets lie outside `src/`.
    scratch.member(
        "lunarlight-fuzz",
        "[[bin]]\nname = \"one\"\npath = \"fuzz_targets/one.rs\"\n\n[[bin]]\nname = \"two\"\npath = \"fuzz_targets/two.rs\"\n",
    );
    scratch.write(
        "crates/lunarlight-fuzz/fuzz_targets/one.rs",
        "fn main() { Some(1).expect(\"a fault is reported by stopping\"); panic!(\"so\"); }\n",
    );
    scratch.write(
        "crates/lunarlight-fuzz/fuzz_targets/two.rs",
        "mod shared;\n#[allow(dead_code)]\nfn main() { unsafe { shared::call() } }\n",
    );
    scratch.write(
        "crates/lunarlight-fuzz/fuzz_targets/shared/mod.rs",
        "#[derive(Debug)]\npub struct Delivery { pub api_key: String }\npub fn call() { todo!() }\n",
    );
    // Any other crate is held to the ban, in a root outside `src/` too: in
    // a directory of its own, or directly in the crate's, where its tests
    // lie as well.
    scratch.member(
        "tool",
        &format!("[[bin]]\nname = \"tool\"\npath = \"bins/tool.rs\"\n\n{LINTS}"),
    );
    scratch.write(
        "crates/tool/bins/tool.rs",
        &format!("{ROOT}mod part;\nfn main() {{ part::run(); }}\n"),
    );
    scratch.write(
        "crates/tool/bins/part.rs",
        "pub fn run() { Some(1).unwrap(); }\n",
    );
    scratch.member("flat", &format!("[lib]\npath = \"lib.rs\"\n\n{LINTS}"));
    scratch.write(
        "crates/flat/lib.rs",
        &format!("{ROOT}pub fn run() {{ Some(1).unwrap(); }}\n"),
    );
    scratch.write(
        "crates/flat/tests/it.rs",
        "#[test]\nfn it() { Some(1).unwrap(); }\n",
    );
    scratch.lock();

    let workspace = Workspace::read(&scratch.0).expect("the workspace is read");
    let found: Vec<String> = source::findings(&TABLE, &workspace)
        .expect("every source is read")
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(
        found,
        [
            "crates/flat/lib.rs:4: `unwrap(` outside #[cfg(test)]; answer an error value instead",
            "crates/lunarlight-fuzz/fuzz_targets/shared/mod.rs:2: `api_key` may hold a credential and its type derives Debug, Display or Serialize; hold it in a Secret or a SecretText",
            "crates/lunarlight-fuzz/fuzz_targets/two.rs:2: a lint is suppressed here; change the code, or change the rule for everyone",
            "crates/lunarlight-fuzz/fuzz_targets/two.rs:3: `unsafe` in a crate that forbids it; only a crate whose row allows it may hold it",
            "crates/tool/bins/part.rs:1: `unwrap(` outside #[cfg(test)]; answer an error value instead",
        ]
    );
}

#[test]
fn every_version_written_by_hand_is_held_to_the_root_manifest_s() {
    let scratch = Scratch::new("versions");
    scratch.write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"1.2.3\"\n",
    );
    scratch.write(
        "crates/kept/Cargo.toml",
        "[package]\nname = \"kept\"\nversion.workspace = true\n",
    );
    scratch.write(
        "bindings/php/Cargo.toml",
        "[workspace.package]\nversion = \"1.2.3\"\n\n[package]\nversion.workspace = true\n",
    );
    scratch.write(
        "standalone/a/Cargo.toml",
        "[workspace.package]\nversion = \"1.2.3\"\n\n[dependencies]\nkept = { path = \"../../crates/kept\", version = \"1.2.3\" }\nserde = { version = \"1.0.0\" }\n",
    );
    scratch.write(
        "packages/ts/a/package.json",
        "{\n  \"version\": \"1.2.3\"\n}\n",
    );
    scratch.write("packages/ts/package.json", "{ \"private\": true }\n");
    scratch.write(
        "packages/ts/a/src/wasm.ts",
        "export const VERSION = '1.2.3';\nexport const FORMAT = 1;\n",
    );
    scratch.write("packages/php/a/composer.json", "{ \"name\": \"a/a\" }\n");
    scratch.write(
        "bindings/php/composer.json",
        "{\n  \"type\": \"php-ext\",\n  \"php-ext\": { \"extension-name\": \"a\" }\n}\n",
    );
    scratch.write("packages/ts/a/README.md", "const VERSION = '9.9.9';\n");
    scratch.write(
        ".docs/start/a.md",
        "# A\n\n```toml\nlunarlight-a = \"1.2.3\"\n```\n",
    );
    scratch.write(
        "crates/kept/tests/starter/a/Cargo.toml.txt",
        "[package]\nversion = \"0.1.0\"\n\n[dependencies]\nlunarlight-a = \"1.2.3\"\n",
    );
    scratch.write(
        "packages/python/a/pyproject.toml",
        "[project]\nname = \"lunarlight-a\"\nversion = \"1.2.3\"\ndependencies = [\"lunarlight-native==1.2.3\", \"pytest==9.2.0\"]\n",
    );
    scratch.write(
        "packages/python/a/src/lunarlight/a/__init__.py",
        "VERSION: Final = \"1.2.3\"\nlunarlight_native.require(\"a\", VERSION)\n",
    );
    scratch.write(
        "packages/go/version.go",
        "package a\n\n// Version is the module's.\nconst Version = \"1.2.3\"\n",
    );
    scratch.write(
        "packages/swift/A/Version.swift",
        "/// The version.\npublic let version = \"1.2.3\"\n",
    );
    for built in ["dist", "node_modules/dep", ".cache", "vendor/dep"] {
        scratch.write(
            &format!("packages/ts/a/{built}/package.json"),
            "{ \"version\": \"9.9.9\" }\n",
        );
    }
    assert_eq!(
        versions::check(&scratch.0).expect("the tree is read"),
        Vec::<String>::new()
    );
    let stated: Vec<(String, usize)> = versions::stated(&scratch.0)
        .expect("the tree is read")
        .into_iter()
        .map(|stated| (stated.file, stated.line))
        .collect();
    assert_eq!(
        stated,
        [
            (".docs/start/a.md".to_owned(), 4),
            ("Cargo.toml".to_owned(), 5),
            ("bindings/php/Cargo.toml".to_owned(), 2),
            ("crates/kept/tests/starter/a/Cargo.toml.txt".to_owned(), 5),
            ("packages/go/version.go".to_owned(), 4),
            ("packages/python/a/pyproject.toml".to_owned(), 3),
            ("packages/python/a/pyproject.toml".to_owned(), 4),
            (
                "packages/python/a/src/lunarlight/a/__init__.py".to_owned(),
                1
            ),
            ("packages/swift/A/Version.swift".to_owned(), 2),
            ("packages/ts/a/package.json".to_owned(), 2),
            ("packages/ts/a/src/wasm.ts".to_owned(), 1),
            ("standalone/a/Cargo.toml".to_owned(), 2),
            ("standalone/a/Cargo.toml".to_owned(), 5),
        ]
    );

    // A release that moves the root's version and forgets the rest.
    scratch.write(
        "Cargo.toml",
        "[workspace]\nmembers = [\"crates/*\"]\n\n[workspace.package]\nversion = \"1.3.0\"\n",
    );
    scratch.write(
        "packages/php/a/src/Extension.php",
        "<?php\nfinal class Extension\n{\n    public const string VERSION = '1.2.3';\n}\n",
    );
    scratch.write(
        "packages/php/a/composer.json",
        "{\n  \"name\": \"a/a\",\n  \"version\": \"1.2.3\",\n  \"require\": {\n    \"ext-json\": \"*\",\n    \"ext-a\": \"1.2.3\"\n  },\n  \"config\": {\n    \"platform\": {\n      \"php\": \"8.4.1\",\n      \"ext-a\": \"1.2.3\"\n    }\n  }\n}\n",
    );
    assert_eq!(
        versions::check(&scratch.0).expect("the tree is read"),
        [
            ".docs/start/a.md:4: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "bindings/php/Cargo.toml:2: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "crates/kept/tests/starter/a/Cargo.toml.txt:5: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "packages/go/version.go:4: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "packages/php/a/composer.json:3: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "packages/php/a/composer.json:6: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "packages/php/a/composer.json:11: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "packages/python/a/pyproject.toml:3: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "packages/python/a/pyproject.toml:4: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "packages/python/a/src/lunarlight/a/__init__.py:1: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "packages/swift/A/Version.swift:2: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "packages/ts/a/package.json:2: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "packages/ts/a/src/wasm.ts:1: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "standalone/a/Cargo.toml:2: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
            "standalone/a/Cargo.toml:5: says version 1.2.3, and [workspace.package] of the root Cargo.toml says 1.3.0; write 1.3.0",
        ]
    );

    scratch.write("Cargo.toml", "[workspace]\n");
    assert_eq!(
        versions::check(&scratch.0).expect("the tree is read"),
        [
            "Cargo.toml gives no version in [workspace.package], which every other version is held to"
        ]
    );
    scratch.write("packages/ts/a/src/bytes.ts", "");
    fs::write(scratch.0.join("packages/ts/a/src/bytes.ts"), [0xff, 0xfe]).expect("it is written");
    let error = versions::stated(&scratch.0).expect_err("the source is not UTF-8");
    assert!(error.to_string().contains("bytes.ts could not be read: "));
    assert!(versions::check(&scratch.0.join("nowhere")).is_err());
}

#[test]
fn a_source_that_cannot_be_read_is_an_error_naming_it() {
    let nowhere = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-directory");
    let workspace = Workspace {
        root: nowhere.clone(),
        packages: vec![lunarlight_arch::workspace::Package {
            name: "lunarlight-http".to_owned(),
            directory: nowhere.clone(),
            ..Default::default()
        }],
    };
    let error = source::findings(&TABLE, &workspace).expect_err("there is no manifest to read");
    assert!(error.to_string().starts_with(&format!(
        "{} could not be read: ",
        nowhere.join("Cargo.toml").display()
    )));
}

#[test]
fn every_vector_on_disk_is_checked_and_named_by_its_path() {
    let scratch = Scratch::new("vectors");
    scratch.write("vectors/README.md", "Not a vector.\n");
    scratch.write(
        "vectors/webhook/stripe/valid.json",
        r#"{ "component": "webhook", "case": "stripe/valid", "input": {}, "expect": { "ok": 1 } }"#,
    );
    scratch.write(
        "vectors/webhook/stripe/other.json",
        r#"{ "component": "webhook", "case": "stripe/valid", "input": {}, "expect": { "ok": 1 } }"#,
    );
    scratch.write("vectors/webhook/stripe/body.txt", "not a vector either");
    let found = vectors::check(&TABLE, &scratch.0).expect("the vectors are read");
    assert_eq!(
        found,
        ["vectors/webhook/stripe/other.json names another case than its path, `stripe/other`"]
    );
}

#[test]
fn a_vector_that_is_not_text_is_an_error_naming_it() {
    let scratch = Scratch::new("bytes");
    let file = scratch.0.join("vectors/webhook/bytes.json");
    fs::create_dir_all(scratch.0.join("vectors/webhook")).expect("the directory is made");
    fs::write(&file, [0xff, 0xfe]).expect("the file is written");
    let error = vectors::check(&TABLE, &scratch.0).expect_err("the file is not UTF-8");
    assert!(
        error
            .to_string()
            .starts_with(&format!("{} could not be read: ", file.display()))
    );
}

#[test]
fn a_workspace_without_a_vectors_directory_is_an_error_naming_it() {
    let scratch = Scratch::new("no-vectors");
    let error = vectors::check(&TABLE, &scratch.0).expect_err("there is no directory to read");
    assert!(error.to_string().starts_with(&format!(
        "{} could not be read: ",
        scratch.0.join("vectors").display()
    )));
}
