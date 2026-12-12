use super::*;
use crate::table::TABLE;

const FILE: &str = "crates/lunarlight-arch/src/table.rs";

fn outside(manifest: &str) -> Vec<(usize, String)> {
    outside_the_table(manifest)
        .into_iter()
        .map(|outside| (outside.line, outside.name))
        .collect()
}

fn named(line: usize, name: &str) -> (usize, String) {
    (line, name.to_owned())
}

#[test]
fn a_dependency_taken_from_the_workspace_is_inside() {
    let manifest = "\
[package]
name = \"a\"
version = \"1\"

[dependencies]
serde.workspace = true
jiff = { workspace = true, features = [\"std\"] }
js-sys = {workspace=true, optional = true}

[dev-dependencies]
serde_json.workspace = true

[lints]
workspace = true
";
    assert_eq!(outside(manifest), []);
}

#[test]
fn a_version_a_path_or_a_git_source_of_its_own_is_outside() {
    let manifest = "\
[dependencies]
serde = \"1\"
local = { path = \"../local\" }
forked = { git = \"https://example.com/forked\" }
dotted.version = \"1\"

[dev-dependencies]
tested = \"2\"

[build-dependencies]
built = \"3\"
";
    assert_eq!(
        outside(manifest),
        [
            named(2, "serde"),
            named(3, "local"),
            named(4, "forked"),
            named(5, "dotted"),
            named(8, "tested"),
            named(11, "built"),
        ]
    );
}

#[test]
fn a_dependency_of_one_target_is_read_like_any_other() {
    let manifest = "\
[target.'cfg(unix)'.dependencies]
inside.workspace = true
outside = \"1\"

[target.wasm32-unknown-unknown.dev-dependencies.tabled]
version = \"1\"
";
    assert_eq!(outside(manifest), [named(3, "outside"), named(5, "tabled")]);
}

#[test]
fn a_dependency_written_as_a_table_inherits_by_its_workspace_key() {
    let inside = "[dependencies.serde]\nworkspace = true\nfeatures = [\"derive\"]\n";
    assert_eq!(outside(inside), []);
    let own = "[dependencies.serde]\nversion = \"1\"\nfeatures = [\"derive\"]\n";
    assert_eq!(outside(own), [named(1, "serde")]);
    let unset = "[dependencies.serde]\nworkspace = false\n[dependencies.other]\n";
    assert_eq!(outside(unset), [named(1, "serde"), named(3, "other")]);
}

#[test]
fn a_dependency_inherits_when_any_of_its_dotted_keys_says_so() {
    let manifest = "\
[dependencies]
serde.features = [\"derive\"]
serde.workspace = true
alone.features = [\"derive\"]
unset.workspace = false
";
    assert_eq!(outside(manifest), [named(4, "alone"), named(5, "unset")]);
}

#[test]
fn only_the_dependency_tables_are_read() {
    let manifest = "\
[package]
name = \"a\"
version = \"1\"

[features]
default = [\"std\"]

[package.metadata.dependencies]
not-one = \"1\"

[not-dependencies]
nor-this = \"1\"

[xdependencies.name]
version = \"1\"

[workspace.dependencies]
declared = \"1\"
";
    assert_eq!(outside(manifest), []);
    assert_eq!(outside("[features]\nserde = [\"dep:serde\"]\n"), []);
    assert_eq!(outside("serde = \"1\"\n"), []);
}

#[test]
fn comments_and_the_lines_a_value_continues_on_are_not_dependencies() {
    let manifest = "\
[dependencies]
# commented = \"1\"
serde = { workspace = true, features = [
    \"derive\",
] }
jiff.workspace = true # outside = \"1\"
\"quoted\" = \"1\"
 = \"1\"
";
    assert_eq!(outside(manifest), []);
}

#[test]
fn an_inline_table_inherits_only_by_a_workspace_key_of_its_own() {
    assert_eq!(
        outside("[dependencies]\nserde = \"workspace=true\"\n"),
        [named(2, "serde")]
    );
    assert_eq!(
        outside("[dependencies]\nserde.features = { workspace = true }\n"),
        [named(2, "serde")]
    );
    assert_eq!(
        outside("[dependencies]\nserde = { workspace = false }\n"),
        [named(2, "serde")]
    );
    assert_eq!(
        outside("[dependencies]\nserde.workspace = \"true\"\n"),
        [named(2, "serde")]
    );
}

#[test]
fn a_header_names_a_dependency_table_only_by_its_last_keys() {
    assert!(dependency_table("dependencies"));
    assert!(dependency_table("dev-dependencies"));
    assert!(dependency_table("target.x.build-dependencies"));
    assert!(dependency_table("target.'cfg(unix)'.dependencies"));
    assert!(!dependency_table("dependencies.serde"));
    assert!(!dependency_table("workspace.dependencies"));
    assert!(!dependency_table("target.dependencies"));
    assert!(!dependency_table("targets.x.dependencies"));
    assert!(!dependency_table("target.xdependencies"));
    assert!(!dependency_table("xdependencies"));
    assert!(matches!(placed("dependencies"), Place::Table));
    assert!(matches!(placed("build-dependencies.cc"), Place::One("cc")));
    assert!(matches!(placed("package"), Place::Elsewhere));
    assert!(matches!(placed("dependencies.'quoted'"), Place::Elsewhere));
    assert!(matches!(
        placed("target.x.dependencies.serde"),
        Place::One("serde")
    ));
    assert!(matches!(placed("dependencies.x.y"), Place::Elsewhere));
    assert!(matches!(placed("workspace.dependencies"), Place::Elsewhere));
}

#[test]
fn a_bare_key_is_letters_digits_and_the_three_marks() {
    assert!(bare("serde_json"));
    assert!(bare("js-sys.workspace"));
    assert!(bare("a1"));
    assert!(!bare(""));
    assert!(!bare("\"quoted\""));
    assert!(!bare("with space"));
}

const SHARED: &str = "\
allow-unwrap-in-tests = true
# Names that are written in prose as their owners write them.
doc-valid-idents = [\"NightWorks\", \"..\"]

# Why the bans are here.
disallowed-methods = [
  { path = \"std::env::var\", reason = \"the environment is read through Secrets\" },
  { path = \"std::time::SystemTime::now\", reason = \"time is read through Clock\" },
  # { path = \"std::commented::out\", reason = \"not a ban\" },
]
disallowed-types = [
  { path = \"std::fs::File\", reason = \"the filesystem belongs to the caller\" },
  { path = \"std::process::Command\", reason = \"a component spawns no process\" },
]
";

/// The workspace's file with the ban on starting a process left out, which
/// the crate that may hold `unsafe` carries for the test that starts PHP.
const STARTS: &str = "\
allow-unwrap-in-tests = true
doc-valid-idents = [\"NightWorks\", \"..\"]
disallowed-methods = [
  { path = \"std::env::var\", reason = \"the environment is read through Secrets\" },
  { path = \"std::time::SystemTime::now\", reason = \"time is read through Clock\" },
]
disallowed-types = [
  { path = \"std::fs::File\", reason = \"the filesystem belongs to the caller\" },
]
";

/// The workspace's file with the clock's ban left out, and a reason of the
/// crate's own on another.
const LIFTED: &str = "\
# The workspace's clippy.toml, less one ban.
allow-unwrap-in-tests = true
doc-valid-idents = [\"NightWorks\", \"..\"]
disallowed-methods = [
  { path = \"std::env::var\", reason = \"a reason of this crate's own\" },
]
disallowed-types = [
  { path=\"std::fs::File\", reason = \"the filesystem belongs to the caller\" },
  { path = \"std::process::Command\", reason = \"a component spawns no process\" },
]
";

const NOW: &str = "std::time::SystemTime::now";

#[test]
fn the_bans_of_a_clippy_toml_are_its_paths_outside_comments() {
    let paths: Vec<&str> = banned(SHARED).into_iter().collect();
    assert_eq!(
        paths,
        [
            "std::env::var",
            "std::fs::File",
            "std::process::Command",
            NOW
        ]
    );
    assert_eq!(banned("allow-unwrap-in-tests = true\n").len(), 0);
    assert_eq!(banned("{ path }\n{ path = 1 }\n{ path = \"open\n").len(), 0);
}

#[test]
fn the_settings_of_a_clippy_toml_are_its_lines_that_are_no_ban() {
    let lines: Vec<&str> = settings(SHARED).into_iter().collect();
    assert_eq!(
        lines,
        [
            "allow-unwrap-in-tests = true",
            "doc-valid-idents = [\"NightWorks\", \"..\"]"
        ]
    );
}

#[test]
fn a_copy_less_exactly_the_lifted_bans_has_not_drifted() {
    assert_eq!(drift(SHARED, LIFTED, &[NOW], FILE), [] as [String; 0]);
    assert_eq!(drift(SHARED, SHARED, &[], FILE), [] as [String; 0]);
    let stricter = format!("{LIFTED}disallowed-macros = [\n  {{ path = \"std::dbg\" }},\n]\n");
    assert_eq!(
        drift(SHARED, &stricter, &[NOW], FILE),
        [] as [String; 0],
        "a crate may ban more than the workspace does"
    );
}

#[test]
fn a_ban_the_copy_leaves_out_unlifted_is_named() {
    assert_eq!(
        drift(SHARED, LIFTED, &[], FILE),
        [
            "does not ban std::time::SystemTime::now, which the workspace's clippy.toml bans; repeat the ban, or lift it for this crate in crates/lunarlight-arch/src/table.rs with the reason"
        ]
    );
}

#[test]
fn a_lifted_ban_the_copy_still_holds_or_the_workspace_never_had_is_named() {
    assert_eq!(
        drift(SHARED, SHARED, &[NOW], FILE),
        [
            "still bans std::time::SystemTime::now, which the table lifts for this crate; drop it from the row in crates/lunarlight-arch/src/table.rs"
        ]
    );
    assert_eq!(
        drift(SHARED, LIFTED, &[NOW, "std::fs::read"], FILE),
        [
            "is allowed std::fs::read by the table, which the workspace's clippy.toml does not ban; drop it from the row in crates/lunarlight-arch/src/table.rs"
        ]
    );
}

#[test]
fn a_setting_the_copy_does_not_repeat_is_named() {
    let without = LIFTED.replace("allow-unwrap-in-tests = true\n", "");
    assert_eq!(
        drift(SHARED, &without, &[NOW], FILE),
        ["does not repeat `allow-unwrap-in-tests = true` from the workspace's clippy.toml"]
    );
}

#[test]
fn a_list_is_repeated_when_it_holds_every_item_and_may_hold_more() {
    let none: [String; 0] = [];
    let more = SHARED.replace(
        "[\"NightWorks\", \"..\"]",
        "[ \"DynamoDB\",\"NightWorks\" , \"..\", ]",
    );
    assert_ne!(more, SHARED);
    assert_eq!(unrepeated(SHARED, &more), none);
    let fewer = SHARED.replace("[\"NightWorks\", \"..\"]", "[\"DynamoDB\", \"..\"]");
    assert_eq!(
        unrepeated(SHARED, &fewer),
        ["does not repeat \"NightWorks\" of `doc-valid-idents` from the workspace's clippy.toml"]
    );
    let empty = SHARED.replace("[\"NightWorks\", \"..\"]", "[]");
    assert_eq!(unrepeated(SHARED, &empty).len(), 2);
    let gone = SHARED.replace("doc-valid-idents = [\"NightWorks\", \"..\"]\n", "");
    assert_eq!(
        unrepeated(SHARED, &gone),
        [
            "does not repeat `doc-valid-idents = [\"NightWorks\", \"..\"]` from the workspace's clippy.toml"
        ]
    );
    let other = SHARED.replace(
        "doc-valid-idents = [\"NightWorks\", \"..\"]",
        "other-list = [\"NightWorks\", \"..\"]",
    );
    assert_eq!(unrepeated(SHARED, &other).len(), 1);
    let changed = SHARED.replace(
        "allow-unwrap-in-tests = true",
        "allow-unwrap-in-tests = false",
    );
    assert_eq!(
        unrepeated(SHARED, &changed),
        ["does not repeat `allow-unwrap-in-tests = true` from the workspace's clippy.toml"]
    );
    assert_eq!(
        unrepeated(SHARED, ""),
        [
            "does not repeat `allow-unwrap-in-tests = true` from the workspace's clippy.toml",
            "does not repeat `doc-valid-idents = [\"NightWorks\", \"..\"]` from the workspace's clippy.toml",
        ]
    );
    assert_eq!(unrepeated("", SHARED), none, "a crate may set more");
}

/// A directory of this test's own, removed when the test ends however it
/// ends.
struct Scratch(lunarlight_testkit::Scratch);

impl Scratch {
    fn new(name: &str) -> Self {
        Self(
            lunarlight_testkit::Scratch::new(&format!("lunarlight-arch-manifests-{name}"))
                .expect("the directory is made"),
        )
    }

    /// A member with a manifest, and with `config` as its own `clippy.toml`
    /// when one is given.
    fn member(&self, directory: &str, name: &str, manifest: &str, config: Option<&str>) -> Package {
        let member = self.0.join("crates").join(directory);
        std::fs::create_dir_all(&member).expect("the directory is made");
        std::fs::write(member.join("Cargo.toml"), manifest).expect("the manifest is written");
        if let Some(config) = config {
            std::fs::write(member.join("clippy.toml"), config).expect("the file is written");
        }
        Package {
            name: name.to_owned(),
            own_clippy_config: config.is_some(),
            directory: member,
            ..Package::default()
        }
    }

    fn findings(&self, packages: Vec<Package>) -> Result<Vec<String>, String> {
        std::fs::write(self.0.join("clippy.toml"), SHARED).expect("the file is written");
        let workspace = Workspace {
            root: self.0.to_path_buf(),
            packages,
        };
        findings(&TABLE, &workspace)
            .map(|found| found.iter().map(ToString::to_string).collect())
            .map_err(|error| error.to_string())
    }
}

const MANIFEST: &str = "[package]\nname = \"member\"\n\n[dependencies]\nserde.workspace = true\n";

#[test]
fn a_dependency_outside_the_table_is_found_with_its_manifest_and_line() {
    let scratch = Scratch::new("outside");
    let member = scratch.member(
        "member",
        "lunarlight-http",
        "[package]\nname = \"member\"\n\n[dependencies]\nserde = \"1\"\n",
        None,
    );
    assert_eq!(
        scratch.findings(vec![member]),
        Ok(vec![
            "crates/member/Cargo.toml:5: declares serde on its own; declare it in [workspace.dependencies] of its workspace's Cargo.toml and name it here with `workspace = true`".to_owned()
        ])
    );
}

#[test]
fn a_crate_under_every_ban_carries_no_clippy_toml() {
    let scratch = Scratch::new("stray");
    let packages = vec![
        scratch.member("kept", "lunarlight-problem", MANIFEST, None),
        scratch.member("http", "lunarlight-http", MANIFEST, Some(SHARED)),
        scratch.member("new", "lunarlight-unplaced", MANIFEST, Some(SHARED)),
    ];
    assert_eq!(
        scratch.findings(packages),
        Ok(vec![
            "crates/http/clippy.toml:1: is a clippy.toml of lunarlight-http's own, which lifts the workspace's bans on ambient I/O; delete it, or say in crates/lunarlight-arch/src/table.rs which bans it lifts and why".to_owned(),
            "crates/new/clippy.toml:1: is a clippy.toml of lunarlight-unplaced's own, which lifts the workspace's bans on ambient I/O; delete it, or say in crates/lunarlight-arch/src/table.rs which bans it lifts and why".to_owned(),
        ]),
        "a crate the table does not place is under every ban"
    );
}

#[test]
fn an_adapter_and_the_tooling_carry_whatever_clippy_toml_they_need() {
    let scratch = Scratch::new("own");
    let packages = vec![
        scratch.member("arch", "lunarlight-arch", MANIFEST, Some(OWN)),
        scratch.member("fetch", "lunarlight-egress-fetch", MANIFEST, Some(OWN)),
        scratch.member("spin", "lunarlight-egress-spin", MANIFEST, None),
    ];
    assert_eq!(scratch.findings(packages), Ok(Vec::new()));
}

/// The settings of the workspace's file, one more name, and no ban.
const OWN: &str =
    "allow-unwrap-in-tests = true\ndoc-valid-idents = [\"DynamoDB\", \"NightWorks\", \"..\"]\n";

#[test]
fn a_clippy_toml_with_bans_of_its_own_still_repeats_every_other_setting() {
    let scratch = Scratch::new("settings");
    let packages = vec![
        scratch.member("arch", "lunarlight-arch", MANIFEST, Some("")),
        scratch.member(
            "fetch",
            "lunarlight-egress-fetch",
            MANIFEST,
            Some("allow-unwrap-in-tests = true\ndoc-valid-idents = [\"..\"]\n"),
        ),
    ];
    assert_eq!(
        scratch.findings(packages),
        Ok(vec![
            "crates/arch/clippy.toml:1: does not repeat `allow-unwrap-in-tests = true` from the workspace's clippy.toml".to_owned(),
            "crates/arch/clippy.toml:1: does not repeat `doc-valid-idents = [\"NightWorks\", \"..\"]` from the workspace's clippy.toml".to_owned(),
            "crates/fetch/clippy.toml:1: does not repeat \"NightWorks\" of `doc-valid-idents` from the workspace's clippy.toml".to_owned(),
        ])
    );
}

#[test]
fn a_crate_with_lifted_bans_carries_the_workspace_s_file_less_exactly_those() {
    let scratch = Scratch::new("lifted");
    let kept = scratch.member("clock", "lunarlight-clock", MANIFEST, Some(LIFTED));
    assert_eq!(scratch.findings(vec![kept]), Ok(Vec::new()));

    let drifted = scratch.member("clock", "lunarlight-clock", MANIFEST, Some(""));
    let found = scratch.findings(vec![drifted]).expect("the files are read");
    assert_eq!(found.len(), 5, "three bans and two settings are gone");
    assert_eq!(
        found.first().map(String::as_str),
        Some(
            "crates/clock/clippy.toml:1: does not ban std::env::var, which the workspace's clippy.toml bans; repeat the ban, or lift it for this crate in crates/lunarlight-arch/src/table.rs with the reason"
        )
    );
}

#[test]
fn a_crate_with_lifted_bans_and_no_clippy_toml_is_named() {
    let scratch = Scratch::new("missing");
    let bare = scratch.member("clock", "lunarlight-clock", MANIFEST, None);
    assert_eq!(
        scratch.findings(vec![bare]),
        Ok(vec![
            "crates/clock/clippy.toml:1: is missing: the table lifts bans for lunarlight-clock, which carries no clippy.toml of its own; drop the lift from its row".to_owned()
        ])
    );
}

#[test]
fn a_file_that_cannot_be_read_is_an_error_naming_it() {
    let scratch = Scratch::new("unread");
    let mut gone = scratch.member("clock", "lunarlight-clock", MANIFEST, None);
    gone.own_clippy_config = true;
    assert_eq!(
        scratch
            .findings(vec![gone])
            .map_err(|error| error.split(": ").next().map(str::to_owned)),
        Err(Some(format!(
            "{} could not be read",
            scratch.0.join("crates/clock/clippy.toml").display()
        )))
    );

    let nowhere = Package {
        name: "lunarlight-http".to_owned(),
        directory: scratch.0.join("no-such-directory"),
        ..Package::default()
    };
    assert!(scratch.findings(vec![nowhere]).is_err());

    let rootless = Workspace {
        root: scratch.0.join("no-such-directory"),
        packages: Vec::new(),
    };
    assert!(
        findings(&TABLE, &rootless).is_err(),
        "the workspace's own clippy.toml is what a copy is held against"
    );
}

const LINTED: &str = "[workspace]\n\n[workspace.lints.rust]\nunsafe_code = \"forbid\"\nmissing_docs = \"deny\"\n\n[workspace.lints.clippy]\ntodo = \"deny\"\n";

const INHERITS: &str = "[package]\nname = \"member\"\n\n[lints]\nworkspace = true\n";

#[test]
fn the_crate_that_may_hold_unsafe_sets_every_lint_of_the_root_as_strictly() {
    let scratch = Scratch::new("copied");
    std::fs::write(scratch.0.join("Cargo.toml"), LINTED).expect("the manifest is written");
    let copy = "[package]\nname = \"member\"\n\n[lints.rust]\nmissing_docs = \"forbid\"\n\n[lints.clippy]\ntodo = \"deny\"\nundocumented_unsafe_blocks = \"deny\"\n";
    let kept = scratch.member("php", "lunarlight-php", copy, Some(STARTS));
    assert_eq!(scratch.findings(vec![kept]), Ok(Vec::new()));

    let behind = copy
        .replace("todo = \"deny\"\n", "")
        .replace("missing_docs = \"forbid\"", "missing_docs = \"warn\"");
    let behind = scratch.member("php", "lunarlight-php", &behind, Some(STARTS));
    assert_eq!(
        scratch.findings(vec![behind]),
        Ok(vec![
            "crates/php/Cargo.toml:1: does not set the lint `clippy::todo`, which the root workspace's lints hold at deny; set it as strictly".to_owned(),
            "crates/php/Cargo.toml:5: sets the lint `missing_docs` to warn, which the root workspace's lints hold at deny; set it as strictly".to_owned(),
        ]),
        "`unsafe_code` is the one lint it is not asked for"
    );
}

#[test]
fn a_crate_that_inherits_or_may_stop_the_process_copies_no_lints() {
    let scratch = Scratch::new("uncopied");
    std::fs::write(scratch.0.join("Cargo.toml"), LINTED).expect("the manifest is written");
    let bare = "[package]\nname = \"member\"\n";
    let packages = vec![
        scratch.member("http", "lunarlight-http", INHERITS, None),
        // `source` names a crate that takes no lints at all.
        scratch.member("problem", "lunarlight-problem", bare, None),
        scratch.member("fuzz", "lunarlight-fuzz", bare, None),
        // The crate that may hold `unsafe` would inherit the lint that
        // forbids it, which the compiler then holds it to.
        scratch.member("php", "lunarlight-php", INHERITS, Some(STARTS)),
    ];
    assert_eq!(scratch.findings(packages), Ok(Vec::new()));
}

#[test]
fn a_crate_of_another_workspace_inherits_lints_as_strict_as_the_root_s() {
    let scratch = Scratch::new("beside");
    std::fs::write(scratch.0.join("Cargo.toml"), LINTED).expect("the manifest is written");
    let apart = scratch.0.join("crates/apart");
    let beside = |manifest: &str, directory: &str, name: &str| Package {
        workspace: apart.clone(),
        ..scratch.member(directory, name, manifest, None)
    };
    let php = |manifest: &str| Package {
        workspace: apart.clone(),
        ..scratch.member("apart/more", "lunarlight-php", manifest, Some(STARTS))
    };
    std::fs::create_dir_all(&apart).expect("the directory is made");
    std::fs::write(apart.join("Cargo.lock"), "").expect("the lockfile is written");
    let own = |lints: &str| format!("{INHERITS}\n[workspace]\nmembers = [\"more\"]\n\n{lints}");

    let same = own(
        "[workspace.lints.rust]\nunsafe_code = \"forbid\"\nmissing_docs = \"deny\"\n[workspace.lints.clippy]\ntodo = \"forbid\"\n",
    );
    let packages = vec![
        beside(&same, "apart", "lunarlight-store-fastly-kv"),
        php(INHERITS),
    ];
    assert_eq!(scratch.findings(packages), Ok(Vec::new()));

    let weaker = own(
        "[workspace.lints.rust]\nunsafe_code = \"deny\"\n\n[workspace.lints.clippy]\ntodo = \"deny\"\n",
    );
    let packages = vec![
        beside(&weaker, "apart", "lunarlight-store-fastly-kv"),
        beside(INHERITS, "apart/more", "lunarlight-store-sqlite"),
    ];
    assert_eq!(
        scratch.findings(packages),
        Ok(vec![
            "crates/apart/Cargo.toml:1: does not set the lint `missing_docs`, which the root workspace's lints hold at deny; set it as strictly".to_owned(),
            "crates/apart/Cargo.toml:11: sets the lint `unsafe_code` to deny, which the root workspace's lints hold at forbid; set it as strictly".to_owned(),
        ]),
        "the table two crates inherit is named once"
    );

    let packages = vec![beside(&weaker, "apart", "lunarlight-fuzz"), php(INHERITS)];
    assert_eq!(
        scratch.findings(packages),
        Ok(vec![
            "crates/apart/Cargo.toml:1: does not set the lint `missing_docs`, which the root workspace's lints hold at deny; set it as strictly".to_owned(),
        ]),
        "a crate that may stop the process is under no lints, and one that may hold `unsafe` is not asked to forbid it"
    );

    let bare = "[package]\nname = \"member\"\n\n[workspace]\n";
    let packages = vec![beside(bare, "apart", "lunarlight-store-fastly-kv")];
    assert_eq!(
        scratch.findings(packages),
        Ok(Vec::new()),
        "`source` names a crate that takes no lints at all"
    );
}
