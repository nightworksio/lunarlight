use super::*;
use crate::table::TABLE;
use crate::workspace::Package;

/// A workspace's file with a comment on a setting, a list of bans on one
/// line, a commented-out ban, and a comment after the last list.
const SHARED: &str = "\
allow-unwrap-in-tests = true
# Names that are written in prose as their owners write them.
doc-valid-idents = [\"NightWorks\", \"..\"]
disallowed-macros = []
avoid-breaking-exported-api = false

# Why the workspace holds the bans.
disallowed-methods = [
  { path = \"std::env::var\", reason = \"the environment is read through Secrets\" },
  { path = \"std::time::SystemTime::now\", reason = \"time is read through Clock\" },
  # { path = \"std::commented::out\", reason = \"not a ban\" },
]
disallowed-types = [
  { path = \"std::process::Command\", reason = \"a component spawns no process\" },
]
# A closing word.
";

const NOW: &str = "std::time::SystemTime::now";

const WHY: &str = "# Why the crate lifts what it lifts,\n# on two lines.\n";

const FILE: &str = "crates/lunarlight-arch/src/table.rs";

#[test]
fn a_crate_that_lifts_a_ban_is_written_every_other_ban_and_every_setting() {
    let expected = format!(
        "{WHY}{WRITTEN}
allow-unwrap-in-tests = true
# Names that are written in prose as their owners write them.
doc-valid-idents = [\"NightWorks\", \"..\"]
disallowed-macros = []
avoid-breaking-exported-api = false

disallowed-methods = [
  {{ path = \"std::env::var\", reason = \"the environment is read through Secrets\" }},
  # {{ path = \"std::commented::out\", reason = \"not a ban\" }},
]
disallowed-types = [
  {{ path = \"std::process::Command\", reason = \"a component spawns no process\" }},
]
# A closing word.
"
    );
    assert_eq!(written(SHARED, WHY, Bans::Lifts(&[NOW])), Some(expected));
}

#[test]
fn a_crate_that_lifts_none_is_written_every_ban_without_the_workspace_s_reason() {
    let expected = format!(
        "{WRITTEN}
allow-unwrap-in-tests = true
# Names that are written in prose as their owners write them.
doc-valid-idents = [\"NightWorks\", \"..\"]
disallowed-macros = []
avoid-breaking-exported-api = false

disallowed-methods = [
  {{ path = \"std::env::var\", reason = \"the environment is read through Secrets\" }},
  {{ path = \"std::time::SystemTime::now\", reason = \"time is read through Clock\" }},
  # {{ path = \"std::commented::out\", reason = \"not a ban\" }},
]
disallowed-types = [
  {{ path = \"std::process::Command\", reason = \"a component spawns no process\" }},
]
# A closing word.
"
    );
    assert_eq!(written(SHARED, "", Bans::Lifts(&[])), Some(expected));
}

#[test]
fn an_adapter_is_written_every_setting_and_no_ban() {
    let expected = format!(
        "{WHY}{WRITTEN}
allow-unwrap-in-tests = true
# Names that are written in prose as their owners write them.
doc-valid-idents = [\"NightWorks\", \"..\"]
avoid-breaking-exported-api = false
# A closing word.
"
    );
    assert_eq!(written(SHARED, WHY, Bans::Own), Some(expected));
}

#[test]
fn a_crate_under_every_ban_is_written_no_file() {
    assert_eq!(written(SHARED, WHY, Bans::Workspace), None);
}

#[test]
fn the_reason_is_the_comment_at_the_top_up_to_the_written_part() {
    assert_eq!(reason(&format!("{WHY}{WRITTEN}\n# Below.\n")), WHY);
    assert_eq!(
        reason(&format!("{WHY}allow-unwrap-in-tests = true\n# Below.\n")),
        WHY
    );
    assert_eq!(reason(&format!("{WRITTEN}\n# Below.\n")), "");
    assert_eq!(reason("allow-unwrap-in-tests = true\n# Below.\n"), "");
    assert_eq!(reason(""), "");
}

#[test]
fn a_file_as_written_differs_in_nothing() {
    let none: [String; 0] = [];
    for bans in [Bans::Lifts(&[NOW]), Bans::Own] {
        let file = written(SHARED, WHY, bans).expect("it is written");
        assert_eq!(differences(SHARED, &file, bans, FILE), none);
    }
}

#[test]
fn a_file_kept_by_hand_or_without_a_reason_is_named() {
    let file = written(SHARED, WHY, Bans::Own).expect("it is written");
    let by_hand = file.replace("avoid-breaking-exported-api = false\n", "");
    assert_eq!(
        differences(SHARED, &by_hand, Bans::Own, FILE),
        [
            "is not what the workspace's clippy.toml and the crate's row in crates/lunarlight-arch/src/table.rs write; write it again with `cargo run -p lunarlight-arch -- clippy --write`"
        ]
    );
    let unsaid = file.replace(WHY, "");
    assert_eq!(
        differences(SHARED, &unsaid, Bans::Own, FILE),
        [
            "says not why the crate lifts the bans its row in crates/lunarlight-arch/src/table.rs lifts; say it in a comment at its top"
        ]
    );
}

#[test]
fn a_lift_of_a_ban_the_workspace_never_had_is_named() {
    let bans = Bans::Lifts(&[NOW, "std::fs::read"]);
    let file = written(SHARED, WHY, bans).expect("it is written");
    assert_eq!(
        differences(SHARED, &file, bans, FILE),
        [
            "is allowed std::fs::read by the table, which the workspace's clippy.toml does not ban; drop it from the row in crates/lunarlight-arch/src/table.rs"
        ]
    );
}

/// A directory of this test's own, removed when the test ends however it
/// ends.
struct Scratch(lunarlight_testkit::Scratch);

impl Scratch {
    fn new(name: &str) -> Self {
        let scratch = Self(
            lunarlight_testkit::Scratch::new(&format!("lunarlight-arch-clippy-{name}"))
                .expect("the directory is made"),
        );
        scratch
            .0
            .write("clippy.toml", SHARED)
            .expect("the workspace's file is written");
        scratch
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.0.join(path)).expect("the file is read")
    }

    /// A member, with `config` as its own `clippy.toml` when one is given.
    fn member(&self, directory: &str, name: &str, config: Option<&str>) -> Package {
        let member = self.0.join("crates").join(directory);
        std::fs::create_dir_all(&member).expect("the directory is made");
        if let Some(config) = config {
            self.0
                .write(format!("crates/{directory}/clippy.toml"), config)
                .expect("the crate's file is written");
        }
        Package {
            name: name.to_owned(),
            own_clippy_config: config.is_some(),
            directory: member,
            ..Package::default()
        }
    }
}

#[test]
fn every_stale_file_is_named_and_written_again_with_its_reason_kept() {
    let scratch = Scratch::new("stale");
    let current = written(SHARED, WHY, Bans::Own).expect("it is written");
    let by_hand = format!("{WHY}allow-unwrap-in-tests = true\n");
    let workspace = Workspace {
        root: scratch.0.to_path_buf(),
        packages: vec![
            scratch.member("clock", "lunarlight-clock", Some(by_hand.as_str())),
            scratch.member("arch", "lunarlight-arch", Some(current.as_str())),
            scratch.member("spin", "lunarlight-egress-wasi", None),
            // A crate under every ban: the rule names its file, which is not
            // written.
            scratch.member("http", "lunarlight-http", Some(by_hand.as_str())),
        ],
    };
    let clock =
        written(SHARED, WHY, TABLE.facts().bans("lunarlight-clock")).expect("it lifts a ban");

    let error = check(&TABLE, &workspace).expect_err("one file is stale");
    assert_eq!(
        error.to_string(),
        "not what `lunarlight-arch clippy --write` writes: crates/clock/clippy.toml"
    );
    assert_eq!(
        write(&TABLE, &workspace).map_err(|error| error.to_string()),
        Ok(vec!["crates/clock/clippy.toml".to_owned()])
    );
    assert_eq!(scratch.read("crates/clock/clippy.toml"), clock);
    assert_eq!(scratch.read("crates/arch/clippy.toml"), current);
    assert_eq!(scratch.read("crates/http/clippy.toml"), by_hand);

    assert!(check(&TABLE, &workspace).is_ok());
    assert_eq!(
        write(&TABLE, &workspace).map_err(|error| error.to_string()),
        Ok(Vec::new())
    );
}

#[test]
fn a_file_that_cannot_be_read_or_written_is_named() {
    let scratch = Scratch::new("unread");
    let mut gone = scratch.member("clock", "lunarlight-clock", None);
    gone.own_clippy_config = true;
    let workspace = Workspace {
        root: scratch.0.to_path_buf(),
        packages: vec![gone],
    };
    let file = scratch.0.join("crates/clock/clippy.toml");
    let read = format!("{} could not be read: ", file.display());
    assert!(matches!(check(&TABLE, &workspace), Err(Error::Read(_))));
    let error = write(&TABLE, &workspace).expect_err("the file is not there");
    assert!(error.to_string().starts_with(&read));

    let rootless = Workspace {
        root: scratch.0.join("no-such-directory"),
        packages: Vec::new(),
    };
    assert!(
        matches!(stale(&TABLE, &rootless), Err(ReadError::Io { .. })),
        "the workspace's own clippy.toml is what a file is written from"
    );

    let scratch = Scratch::new("unwritten");
    let kept = scratch.member("clock", "lunarlight-clock", Some(WHY));
    let mut permissions = std::fs::metadata(scratch.0.join("crates/clock/clippy.toml"))
        .expect("the file is there")
        .permissions();
    permissions.set_readonly(true);
    std::fs::set_permissions(scratch.0.join("crates/clock/clippy.toml"), permissions)
        .expect("the file is made read-only");
    let unwritable = Workspace {
        root: scratch.0.to_path_buf(),
        packages: vec![kept],
    };
    let error = write(&TABLE, &unwritable).expect_err("it cannot be written");
    assert!(error.to_string().starts_with(&format!(
        "{} could not be written: ",
        scratch.0.join("crates/clock/clippy.toml").display()
    )));
    assert!(matches!(error, Error::Write { .. }));
}

#[test]
fn what_was_written_is_said_a_file_to_a_line_or_that_none_was() {
    assert_eq!(
        said(&[
            "crates/a/clippy.toml".to_owned(),
            "crates/b/clippy.toml".to_owned()
        ]),
        "crates/a/clippy.toml\ncrates/b/clippy.toml\n"
    );
    assert_eq!(
        said(&[]),
        "nothing to write: every crate's own clippy.toml is as written\n"
    );
}
