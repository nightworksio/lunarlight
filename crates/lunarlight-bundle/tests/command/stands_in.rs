//! The command itself, run as a program over tools that are scripts: each
//! writes what the tool it stands in for writes, so that a build is taken
//! from its first step to its last, and to each step it can fail at, with
//! nothing compiled and nothing downloaded.

use std::path::Path;
use std::process::Command;

use lunarlight_crypto::Digest;
use lunarlight_spa::{List, Spa};
use lunarlight_testkit::{Program, Scratch};

/// wasm-bindgen, whose glue names its module and a snippet.
const BINDGEN: &str = r#"#!/bin/sh
if [ "$1" = --version ]; then echo "wasm-bindgen 0.2.130"; exit 0; fi
/bin/mkdir -p "$7/snippets/x-1"
printf 'export {};' > "$7/snippets/x-1/inline0.js"
printf "import * as a from './snippets/x-1/inline0.js';\nnew URL('%s_bg.wasm', import.meta.url);\n" "$9" > "$7/$9.js"
/bin/cp "${10}" "$7/$9_bg.wasm"
"#;

/// wasm-opt, which leaves the module as it is.
const OPT: &str = r#"#!/bin/sh
if [ "$1" = --version ]; then echo "wasm-opt version 134 (version_134.a)"; exit 0; fi
/bin/cp "${10}" "${12}"
"#;

const PAGE: &str = "<script type=\"module\" src=\"/notes.js\"></script>";

/// What cargo says of a workspace whose crate is a library that is a module,
/// and a binary beside it.
const METADATA: &str = r#"if [ "$1" = metadata ]; then
echo '{"packages":[{"name":"notes-page","targets":[{"name":"notes_page","kind":["cdylib"]},{"name":"page","kind":["bin"]}]}]}'
exit 0
fi
"#;

/// A workspace with its page, and the programs a build runs, below one
/// directory.
struct Stage(Scratch);

/// How the command ended: its code, what it said and what was wrong.
type Ended = (Option<i32>, String, String);

impl Stage {
    /// The stage `name`, with cargo, rustc and both tools on its PATH.
    fn new(name: &str) -> Self {
        let stage = Self(Scratch::new(name).unwrap());
        stage.0.write("web/index.html", PAGE).unwrap();
        stage.0.write("web/robots.txt", "User-agent: *").unwrap();
        stage.0.write("ws/Cargo.toml", "").unwrap();
        stage.program("rustc", "#!/bin/sh\necho /sysroot\n");
        stage.program("wasm-bindgen", BINDGEN);
        stage.program("wasm-opt", OPT);
        let target = stage.0.path().join("target");
        let target = target.display();
        stage.program(
            "cargo",
            &format!(
                "#!/bin/sh\n{METADATA}/bin/mkdir -p '{target}'\nprintf 'a module' > '{target}/notes_page.wasm'\n\
                 printf '%s\\n' \"$*\" \"$CARGO_ENCODED_RUSTFLAGS\" \"$CARGO_PROFILE_RELEASE_OPT_LEVEL\" > '{target}/asked'\n\
                 echo '{{\"reason\":\"compiler-artifact\",\"target\":{{\"name\":\"notes_page\",\"kind\":[\"cdylib\"]}},\"filenames\":[\"{target}/notes_page.wasm\"]}}'\n"
            ),
        );
        stage
    }

    /// Puts `script` on the PATH as `name`.
    fn program(&self, name: &str, script: &str) {
        let bin = self.0.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        Program::written(&bin.join(name), script).unwrap();
    }

    /// The command run with `more` beside what a build needs.
    fn build(&self, more: &[&str]) -> Ended {
        let needed = [
            "--package",
            "notes-page",
            "--name",
            "notes",
            "--page",
            "web/index.html",
            "--out",
            "dist",
            "--directory",
            "ws",
            "--file",
            "web/robots.txt",
        ];
        self.run(&[&needed, more].concat())
    }

    fn run(&self, arguments: &[&str]) -> Ended {
        self.run_with(&self.0.path().join("bin"), arguments)
    }

    /// The command run with `path` for its PATH.
    fn run_with(&self, path: &Path, arguments: &[&str]) -> Ended {
        let ended = Command::new(env!("CARGO_BIN_EXE_lunarlight-bundle"))
            .args(arguments)
            .current_dir(self.0.path())
            .env("PATH", path)
            .env("CARGO_HOME", self.0.path().join("home"))
            .output()
            .unwrap();
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        (ended.status.code(), text(ended.stdout), text(ended.stderr))
    }

    fn read(&self, file: &str) -> Vec<u8> {
        std::fs::read(self.0.path().join(file)).unwrap()
    }

    /// Whether the file `file` is there.
    fn holds(&self, file: &str) -> bool {
        self.0.path().join(file).is_file()
    }

    /// Pins of both tools for this system, whose archive a curl of the
    /// stage's writes and a tar of it unpacks, each held to `sha256`.
    fn pinned(&self, sha256: &str) {
        self.program(
            "curl",
            "#!/bin/sh\nprintf '%s\\n' \"$*\" >> \"$0.asked\"\nprintf archive > \"$8\"\n",
        );
        let unpacked = |name: &str, script: &str| {
            format!("cat > it/{name} <<'END'\n{script}END\n/bin/chmod 700 it/{name}\n")
        };
        let tar = format!(
            "#!/bin/sh\nPATH=/bin:/usr/bin\nmkdir it\n{}{}",
            unpacked("wasm-bindgen", BINDGEN),
            unpacked("wasm-opt", OPT)
        );
        self.program("tar", &tar);
        let os = if cfg!(target_os = "macos") {
            "darwin"
        } else {
            "linux"
        };
        let system = format!("{os}-{}", std::env::consts::ARCH);
        let pin = |version: &str, name: &str| {
            format!(
                r#"{{"version": "{version}", "builds": {{"{system}": {{"url": "https://a.example/{name}.tar.gz", "sha256": "{sha256}", "member": "it/{name}"}}}}}}"#
            )
        };
        let pins = format!(
            r#"{{"wasm-bindgen": {}, "wasm-opt": {}}}"#,
            pin("0.2.130", "wasm-bindgen"),
            pin("134", "wasm-opt")
        );
        self.0.write("pins.json", pins).unwrap();
    }
}

/// That the command failed at `step` for a reason that holds `why`, and
/// wrote nothing.
fn failed(stage: &Stage, ended: &Ended, step: &str, why: &str) {
    let (code, said, wrong) = ended;
    assert_eq!((*code, said.as_str()), (Some(1), ""), "{wrong}");
    let begins = format!("lunarlight-bundle: {step}: ");
    assert!(wrong.starts_with(&begins) && wrong.contains(why), "{wrong}");
    assert!(!stage.holds("dist/list.json"), "{step}");
}

/// The names of the files a build wrote into `dist` of `stage`.
fn listed(stage: &Stage) -> List {
    let list = String::from_utf8(stage.read("dist/list.json")).unwrap();
    List::read(&list).unwrap()
}

#[test]
fn a_crate_is_built_into_the_files_a_server_serves() {
    let stage = Stage::new("bundle-whole");
    let (code, said, wrong) = stage.build(&["--features", "a,b"]);
    assert_eq!((code, wrong.as_str()), (Some(0), ""));
    assert!(said.starts_with("dist: "), "{said}");
    assert!(
        said.ends_with(" files, of whose module a visitor downloads 8 bytes\n"),
        "{said}"
    );
    let list = listed(&stage);
    let directory = stage.0.path().join("dist");
    let site = Spa::of(&list, |name| std::fs::read(directory.join(name)).ok());
    let site = site.unwrap().path("/").site().unwrap();
    let paths: Vec<&str> = site.paths().collect();
    // The start, the glue and its snippet, the module, the file, and the
    // path of the page.
    assert_eq!(paths.len(), 6, "{paths:?}");
    assert!(paths.contains(&"/robots.txt"), "{paths:?}");
    let snippet = paths.iter().any(|path| path.contains("inline0"));
    assert!(snippet, "{paths:?}");

    let asked = String::from_utf8(stage.read("target/asked")).unwrap();
    let asked: Vec<&str> = asked.lines().collect();
    assert_eq!(
        asked[0],
        "build --locked --release --target wasm32-unknown-unknown --package notes-page --message-format json-render-diagnostics --lib --features a,b"
    );
    let root = |path: &str| stage.0.path().join(path).display().to_string();
    let flags = [
        format!("--remap-path-prefix={}=/cargo", root("home")),
        "--remap-path-prefix=/sysroot=/rust".to_owned(),
        format!("--remap-path-prefix={}=/app", root("ws")),
    ];
    assert_eq!(asked[1], flags.join("\u{1f}"));
    assert_eq!(asked[2], "z");

    // The same again is the same, in place of what was there.
    let before = stage.read("dist/list.json");
    assert_eq!(stage.build(&["--features", "a,b"]).0, Some(0));
    assert_eq!(stage.read("dist/list.json"), before);
}

#[test]
fn an_app_that_is_a_binary_is_built_where_it_is_named() {
    let stage = Stage::new("bundle-binary");
    let cargo = String::from_utf8(stage.read("bin/cargo")).unwrap();
    let library = r#""target":{"name":"notes_page","kind":["cdylib"]}"#;
    assert!(cargo.contains(library), "{cargo}");
    let binary = cargo.replace(library, r#""target":{"name":"page","kind":["bin"]}"#);
    stage.program("cargo", &binary);
    let (code, _, wrong) = stage.build(&["--bin", "page"]);
    assert_eq!((code, wrong.as_str()), (Some(0), ""));
    let asked = String::from_utf8(stage.read("target/asked")).unwrap();
    let asked = asked.lines().next().unwrap();
    assert!(asked.ends_with(" --bin page"), "{asked}");

    let other = Stage::new("bundle-no-binary");
    let ended = other.build(&["--bin", "app"]);
    let why = "`notes-page` has no binary `app`, and --bin names a binary of it: `page`";
    failed(&other, &ended, "compile", why);
    assert!(!other.holds("target/asked"));
}

#[test]
fn an_app_under_a_directory_is_written_and_served_there() {
    let stage = Stage::new("bundle-under");
    let page = PAGE.replace("/notes.js", "/assets/notes.js");
    stage.0.write("web/index.html", page).unwrap();
    let (code, _, wrong) = stage.build(&["--under", "/assets/"]);
    assert_eq!((code, wrong.as_str()), (Some(0), ""));
    let names: Vec<String> = listed(&stage).names().map(str::to_owned).collect();
    let there = names.iter().filter(|name| name.starts_with("assets/"));
    let there: Vec<&String> = there.collect();
    assert!(there.len() >= 4, "{names:?}");
    for name in there {
        assert!(stage.holds(&format!("dist/{name}")), "{name}");
    }
}

#[test]
fn a_path_that_is_written_from_the_directory_of_the_build_is_read_from_there() {
    let stage = Stage::new("bundle-relative");
    let build = [
        "--package",
        "notes-page",
        "--name",
        "notes",
        "--page",
        "web/index.html",
        "--out",
        "dist",
        "--directory",
        "ws",
    ];
    let (code, _, wrong) = stage.run_with(Path::new("bin"), &build);
    assert_eq!((code, wrong.as_str()), (Some(0), ""));
}

/// wasm-bindgen of a crate that hands no JavaScript of its own.
const ALONE: &str = r#"#!/bin/sh
if [ "$1" = --version ]; then echo "wasm-bindgen 0.2.130"; exit 0; fi
printf "new URL('%s_bg.wasm', import.meta.url);\n" "$9" > "$7/$9.js"
/bin/cp "${10}" "$7/$9_bg.wasm"
"#;

#[test]
fn an_app_whose_glue_has_no_snippet_is_built_without_one() {
    let stage = Stage::new("bundle-no-snippet");
    stage.program("wasm-bindgen", ALONE);
    let (code, _, wrong) = stage.build(&[]);
    assert_eq!((code, wrong.as_str()), (Some(0), ""));
    assert!(!listed(&stage).names().any(|name| name.contains("inline0")));
}

#[test]
fn what_cargo_fetched_is_below_the_home_of_whoever_builds_where_nothing_says_where() {
    let stage = Stage::new("bundle-home");
    let home = stage.0.path().join("somebody");
    let ended = Command::new(env!("CARGO_BIN_EXE_lunarlight-bundle"))
        .args(["--package", "notes-page", "--name", "notes"])
        .args(["--page", "web/index.html", "--out", "dist"])
        .args(["--directory", "ws"])
        .current_dir(stage.0.path())
        .env("PATH", stage.0.path().join("bin"))
        .env("HOME", &home)
        .env_remove("CARGO_HOME")
        .output()
        .unwrap();
    assert!(ended.status.success(), "{ended:?}");
    let asked = String::from_utf8(stage.read("target/asked")).unwrap();
    let flag = format!(
        "--remap-path-prefix={}=/cargo",
        home.join(".cargo").display()
    );
    assert!(asked.contains(&flag), "{asked}");
}

#[test]
fn a_directory_the_build_cannot_make_is_named_with_its_step() {
    let stage = Stage::new("bundle-in-the-way");
    stage.0.write("target/notes_page.bundle", "a file").unwrap();
    failed(&stage, &stage.build(&[]), "bind", "cannot be made");

    let stage = Stage::new("bundle-kept-nowhere");
    stage.program("wasm-bindgen", "#!/bin/sh\nexit 1\n");
    stage.pinned(&Digest::of("archive").hex());
    stage.0.write("kept", "a file").unwrap();
    let ended = stage.build(&["--pins", "pins.json", "--tools", "kept"]);
    let why = "`wasm-bindgen` cannot be kept in ";
    failed(&stage, &ended, "tools", why);
}

#[test]
fn a_command_whose_words_reach_nobody_does_not_end_well() {
    let mut full: &mut [u8] = &mut [];
    let help = ["--help".to_owned()];
    let variables = std::collections::BTreeMap::new();
    let code = lunarlight_bundle::run(&help, &variables, &mut full, &mut Vec::new());
    assert_eq!(code, 1);
}

#[test]
fn a_tool_that_is_not_at_its_pin_is_downloaded_once_and_held_to_its_hash() {
    let stage = Stage::new("bundle-download");
    stage.program("wasm-bindgen", "#!/bin/sh\necho wasm-bindgen 0.2.99\n");
    stage.pinned(&Digest::of("archive").hex());
    let with = ["--pins", "pins.json", "--tools", "kept"];
    let (code, _, wrong) = stage.build(&with);
    assert_eq!((code, wrong.as_str()), (Some(0), ""));
    let asked = || String::from_utf8(stage.read("bin/curl.asked")).unwrap();
    assert_eq!(asked().lines().count(), 1, "{}", asked());
    assert!(asked().starts_with("-sSfL --proto =https --tlsv1.2 --retry 3 -o "));
    assert!(asked().ends_with(" https://a.example/wasm-bindgen.tar.gz\n"));
    assert_eq!(stage.build(&with).0, Some(0));
    assert_eq!(asked().lines().count(), 1);
    let kept: Vec<_> = std::fs::read_dir(stage.0.path().join("kept"))
        .unwrap()
        .collect();
    assert_eq!(kept.len(), 1);

    // One that is kept without its tool is downloaded again, in its place.
    let kept = kept.into_iter().next().unwrap().unwrap().path();
    std::fs::remove_file(kept.join("it/wasm-bindgen")).unwrap();
    assert_eq!(stage.build(&with).0, Some(0));
    assert_eq!(asked().lines().count(), 2);

    let other = Stage::new("bundle-other-file");
    other.program("wasm-bindgen", "#!/bin/sh\nexit 1\n");
    other.pinned(&"0".repeat(64));
    let ended = other.build(&with);
    failed(&other, &ended, "tools", "is not the file its pin names");
    // Neither is it unpacked, nor taken for one that was.
    assert!(!other.holds("kept/wasm-bindgen-0.2.130-0000000000000000.part/it/wasm-bindgen"));
    let ended = other.build(&with);
    failed(&other, &ended, "tools", "is not the file its pin names");
}

#[test]
fn a_tool_with_no_build_for_the_system_or_of_another_version_is_refused() {
    let stage = Stage::new("bundle-no-build");
    stage.program("wasm-opt", "#!/bin/sh\necho wasm-opt version 1341\n");
    stage.pinned(&Digest::of("archive").hex());
    let pins = String::from_utf8(stage.read("pins.json")).unwrap();
    let system = pins
        .replace("linux-", "plan9-")
        .replace("darwin-", "plan9-");
    stage.0.write("elsewhere.json", system).unwrap();
    let ended = stage.build(&["--pins", "elsewhere.json"]);
    failed(
        &stage,
        &ended,
        "tools",
        "`wasm-opt` 134 is not on the PATH, and its pin has no build for",
    );
    stage
        .0
        .write("later.json", pins.replace("\"134\"", "\"135\""))
        .unwrap();
    let ended = stage.build(&["--pins", "later.json"]);
    failed(&stage, &ended, "tools", "is not `wasm-opt` 135");
}

/// One on the PATH says what its version is, and is not held to the pin's
/// digest: a build held to the pins downloads each tool, though the one on
/// the PATH says it is of the pin's version.
#[test]
fn a_build_held_to_the_pins_takes_each_tool_only_as_downloaded() {
    let stage = Stage::new("bundle-only-downloaded");
    stage.pinned(&Digest::of("archive").hex());
    let with = ["--pins", "pins.json", "--tools", "kept"];
    let (code, _, wrong) = stage.build(&with);
    assert_eq!((code, wrong.as_str()), (Some(0), ""));
    assert!(!stage.holds("bin/curl.asked"), "the PATH's are taken");
    let (code, _, wrong) = stage.build(&[&with[..], &["--only-downloaded"]].concat());
    assert_eq!((code, wrong.as_str()), (Some(0), ""));
    let asked = String::from_utf8(stage.read("bin/curl.asked")).unwrap();
    let fetched: Vec<_> = asked
        .lines()
        .filter_map(|line| line.rsplit(' ').next())
        .collect();
    assert_eq!(
        fetched,
        [
            "https://a.example/wasm-bindgen.tar.gz",
            "https://a.example/wasm-opt.tar.gz"
        ]
    );

    let pins = String::from_utf8(stage.read("pins.json")).unwrap();
    let elsewhere = pins
        .replace("linux-", "plan9-")
        .replace("darwin-", "plan9-");
    stage.0.write("elsewhere.json", elsewhere).unwrap();
    let (code, _, wrong) = stage.build(&["--pins", "elsewhere.json", "--only-downloaded"]);
    let why = "lunarlight-bundle: tools: `wasm-bindgen` 0.2.130 is taken only as downloaded, and its pin has no build for ";
    assert_eq!(code, Some(1), "{wrong}");
    assert!(wrong.starts_with(why), "{wrong}");
}

#[test]
fn each_step_that_fails_is_named_with_what_to_do() {
    let stage = Stage::new("bundle-fails");
    for (program, script, step, why) in [
        (
            "cargo",
            "#!/bin/sh\necho 'error: no manifest' >&2\nexit 101\n",
            "compile",
            "error: no manifest",
        ),
        (
            "cargo",
            format!("#!/bin/sh\n{METADATA}echo 'error: E0308' >&2\nexit 101\n").as_str(),
            "compile",
            "error: E0308",
        ),
        (
            "cargo",
            format!("#!/bin/sh\n{METADATA}echo '{{}}'\n").as_str(),
            "compile",
            "cargo built no module of `notes-page`",
        ),
        ("rustc", "#!/nowhere\n", "compile", "cannot be started"),
        (
            "wasm-bindgen",
            "#!/bin/sh\n[ \"$1\" = --version ] && echo 0.2.130 && exit 0\necho schema >&2\nexit 1\n",
            "bind",
            "schema",
        ),
        (
            "wasm-opt",
            "#!/bin/sh\n[ \"$1\" = --version ] && echo 134 && exit 0\necho parse >&2\nexit 1\n",
            "shrink",
            "parse",
        ),
    ] {
        let kept = stage.read(&format!("bin/{program}"));
        stage.program(program, script);
        failed(&stage, &stage.build(&[]), step, why);
        stage.program(program, &String::from_utf8(kept).unwrap());
    }
    std::fs::remove_file(stage.0.path().join("bin/rustc")).unwrap();
    failed(
        &stage,
        &stage.build(&[]),
        "compile",
        "`rustc` is not on the PATH",
    );
    stage.program("rustc", "#!/bin/sh\necho /sysroot\n");
    let ended = stage.build(&["--budget", "7"]);
    failed(&stage, &ended, "budget", "1 more than the 7");
    assert!(
        ended
            .2
            .ends_with("raise --budget where it is worth its download.\n")
    );
    let ended = stage.build(&["--asset", "web/none.css"]);
    failed(&stage, &ended, "options", "`web/none.css` cannot be read");
    stage.0.write("web/latin.html", b"\xe9").unwrap();
    let page = [
        "--package",
        "a",
        "--out",
        "dist",
        "--page",
        "web/latin.html",
    ];
    failed(&stage, &stage.run(&page), "options", "is no text in UTF-8");
    let page = [
        "--package",
        "a",
        "--out",
        "dist",
        "--page",
        "web/index.html",
        "--directory",
        "no",
    ];
    failed(&stage, &stage.run(&page), "compile", "`no` is no directory");
    // A page that is kept where the build writes is somebody's still.
    stage.0.write("dist/index.html", PAGE).unwrap();
    failed(
        &stage,
        &stage.build(&[]),
        "write",
        "holds files that no build wrote",
    );
    failed(
        &stage,
        &stage.run(&[]),
        "options",
        "`--package` is not said",
    );
}

#[test]
fn the_command_says_how_it_is_used() {
    let stage = Stage::new("bundle-help");
    let (code, said, wrong) = stage.run(&["--help"]);
    assert_eq!((code, wrong.as_str()), (Some(0), ""));
    assert!(
        said.contains("usage: lunarlight-bundle --package"),
        "{said}"
    );
}
