use std::cell::Cell;
use std::error::Error;

use lunarlight_files::{FilesErrorKind, Names};
use lunarlight_testkit::{FakeFiles, answered};

use super::*;

/// A file of the project a host's tests build and run, `tests/starter/`
/// of the host's crate: what `new field-notes --host HOST` writes. `$host`
/// is the crate's directory beside this one, and a project's manifest is
/// kept there as `Cargo.toml.txt`, so that cargo reads it as no package.
macro_rules! built {
    ($host:literal, $file:literal) => {
        include_str!(concat!(
            "../../../",
            $host,
            "/tests/starter/field-notes/",
            $file
        ))
    };
}

/// Each file of the native process's project, by its path, as its host's
/// tests build it.
const TOKIO_BUILT: &[(&str, &str)] = &[
    (".gitignore", built!("lunarlight-moth-tokio", ".gitignore")),
    (
        "Cargo.toml",
        built!("lunarlight-moth-tokio", "Cargo.toml.txt"),
    ),
    ("README.md", built!("lunarlight-moth-tokio", "README.md")),
    (
        "openapi.json",
        built!("lunarlight-moth-tokio", "openapi.json"),
    ),
    (
        "src/host.rs",
        built!("lunarlight-moth-tokio", "src/host.rs"),
    ),
    ("src/lib.rs", built!("lunarlight-moth-tokio", "src/lib.rs")),
    (
        "src/main.rs",
        built!("lunarlight-moth-tokio", "src/main.rs"),
    ),
    (
        "tests/api.rs",
        built!("lunarlight-moth-tokio", "tests/api.rs"),
    ),
];

/// The same of Cloudflare Workers' project.
const WORKERS_BUILT: &[(&str, &str)] = &[
    (
        ".gitignore",
        built!("lunarlight-moth-workers", ".gitignore"),
    ),
    (
        "Cargo.toml",
        built!("lunarlight-moth-workers", "Cargo.toml.txt"),
    ),
    ("README.md", built!("lunarlight-moth-workers", "README.md")),
    (
        "openapi.json",
        built!("lunarlight-moth-workers", "openapi.json"),
    ),
    (
        "src/host.rs",
        built!("lunarlight-moth-workers", "src/host.rs"),
    ),
    (
        "src/lib.rs",
        built!("lunarlight-moth-workers", "src/lib.rs"),
    ),
    (
        "tests/api.rs",
        built!("lunarlight-moth-workers", "tests/api.rs"),
    ),
    ("worker.js", built!("lunarlight-moth-workers", "worker.js")),
    (
        "wrangler.toml",
        built!("lunarlight-moth-workers", "wrangler.toml"),
    ),
];

/// The same of Spin's project.
const SPIN_BUILT: &[(&str, &str)] = &[
    (".gitignore", built!("lunarlight-moth-spin", ".gitignore")),
    (
        "Cargo.toml",
        built!("lunarlight-moth-spin", "Cargo.toml.txt"),
    ),
    ("README.md", built!("lunarlight-moth-spin", "README.md")),
    (
        "openapi.json",
        built!("lunarlight-moth-spin", "openapi.json"),
    ),
    ("spin.toml", built!("lunarlight-moth-spin", "spin.toml")),
    ("src/host.rs", built!("lunarlight-moth-spin", "src/host.rs")),
    ("src/lib.rs", built!("lunarlight-moth-spin", "src/lib.rs")),
    (
        "tests/api.rs",
        built!("lunarlight-moth-spin", "tests/api.rs"),
    ),
];

/// The same of AWS Lambda's project.
const LAMBDA_BUILT: &[(&str, &str)] = &[
    (".gitignore", built!("lunarlight-moth-lambda", ".gitignore")),
    (
        "Cargo.toml",
        built!("lunarlight-moth-lambda", "Cargo.toml.txt"),
    ),
    ("README.md", built!("lunarlight-moth-lambda", "README.md")),
    (
        "openapi.json",
        built!("lunarlight-moth-lambda", "openapi.json"),
    ),
    (
        "src/host.rs",
        built!("lunarlight-moth-lambda", "src/host.rs"),
    ),
    ("src/lib.rs", built!("lunarlight-moth-lambda", "src/lib.rs")),
    (
        "src/main.rs",
        built!("lunarlight-moth-lambda", "src/main.rs"),
    ),
    (
        "tests/api.rs",
        built!("lunarlight-moth-lambda", "tests/api.rs"),
    ),
];

/// The same of Fastly Compute's project, whose host is a workspace of its
/// own under `standalone/`.
const FASTLY_BUILT: &[(&str, &str)] = &[
    (
        ".gitignore",
        built!("../standalone/lunarlight-moth-fastly", ".gitignore"),
    ),
    (
        "Cargo.toml",
        built!("../standalone/lunarlight-moth-fastly", "Cargo.toml.txt"),
    ),
    (
        "README.md",
        built!("../standalone/lunarlight-moth-fastly", "README.md"),
    ),
    (
        "fastly.toml",
        built!("../standalone/lunarlight-moth-fastly", "fastly.toml"),
    ),
    (
        "openapi.json",
        built!("../standalone/lunarlight-moth-fastly", "openapi.json"),
    ),
    (
        "src/host.rs",
        built!("../standalone/lunarlight-moth-fastly", "src/host.rs"),
    ),
    (
        "src/lib.rs",
        built!("../standalone/lunarlight-moth-fastly", "src/lib.rs"),
    ),
    (
        "src/main.rs",
        built!("../standalone/lunarlight-moth-fastly", "src/main.rs"),
    ),
    (
        "tests/api.rs",
        built!("../standalone/lunarlight-moth-fastly", "tests/api.rs"),
    ),
];

/// Each host, and each file of its project as its tests build it.
const BUILT: [(StarterHost, &[(&str, &str)]); 5] = [
    (StarterHost::Tokio, TOKIO_BUILT),
    (StarterHost::Workers, WORKERS_BUILT),
    (StarterHost::Spin, SPIN_BUILT),
    (StarterHost::Lambda, LAMBDA_BUILT),
    (StarterHost::Fastly, FASTLY_BUILT),
];

/// Each path `new field-notes` writes, in the order they are written in.
const PATHS: [&str; 8] = [
    "field-notes/.gitignore",
    "field-notes/Cargo.toml",
    "field-notes/README.md",
    "field-notes/openapi.json",
    "field-notes/src/host.rs",
    "field-notes/src/lib.rs",
    "field-notes/src/main.rs",
    "field-notes/tests/api.rs",
];

fn starter() -> Starter {
    Starter::new("field-notes", StarterHost::Tokio).unwrap()
}

/// The text `new field-notes --host HOST` writes at `path` of the project.
fn text(host: StarterHost, path: &str) -> String {
    let path = format!("field-notes/{path}");
    let starter = Starter::new("field-notes", host).unwrap();
    let mut files = starter.files().iter();
    let (_, text) = files.find(|(below, _)| below.as_str() == path).unwrap();
    text.clone()
}

fn refused(name: &str) -> StarterError {
    Starter::new(name, StarterHost::Tokio).unwrap_err()
}

/// The program run over `files`, in a directory where `occupied` says
/// whether the project's own holds something: what it came to, and each
/// name `occupied` was asked of.
fn run(args: &[&str], files: &FakeFiles, occupied: bool) -> (Outcome, Vec<String>) {
    let asked = Cell::new(Vec::new());
    let outcome = answered(moth(args.iter().copied(), files, |name| {
        asked.set(vec![name.to_owned()]);
        occupied
    }))
    .unwrap();
    (outcome, asked.take())
}

#[test]
fn each_hosts_project_is_the_one_its_tests_build() {
    for (host, built) in BUILT {
        let starter = Starter::new("field-notes", host).unwrap();
        let paths: Vec<String> = starter
            .files()
            .iter()
            .map(|(path, _)| path.as_str().to_owned())
            .collect();
        let expected: Vec<String> = built
            .iter()
            .map(|(path, _)| format!("field-notes/{path}"))
            .collect();
        assert_eq!(paths, expected, "{host:?}");
        for (path, file) in built {
            assert_eq!(text(host, path), *file, "{host:?} {path}");
        }
    }
}

#[test]
fn a_project_takes_each_crate_of_ours_at_the_version_of_this_one() {
    let version = format!(" = \"{}\"", env!("CARGO_PKG_VERSION"));
    for host in StarterHost::ALL {
        let manifest = text(*host, "Cargo.toml");
        let ours: Vec<&str> = manifest
            .lines()
            .filter(|line| line.starts_with("lunarlight-"))
            .collect();
        assert!(ours.len() >= 5, "{host:?}");
        for line in ours {
            assert!(line.ends_with(&version), "{host:?} {line}");
        }
    }
}

#[test]
fn the_application_its_tests_and_its_contract_are_one_on_every_host() {
    for shared in ["src/lib.rs", "tests/api.rs", "openapi.json"] {
        let tokio = text(StarterHost::Tokio, shared);
        for host in StarterHost::ALL {
            assert_eq!(text(*host, shared), tokio, "{host:?} {shared}");
        }
    }
    assert!(text(StarterHost::Tokio, "src/lib.rs").contains("\npub mod host;\n"));
}

#[test]
fn each_host_gives_the_application_a_store_of_its_own() {
    let hosts: Vec<String> = StarterHost::ALL
        .iter()
        .map(|host| text(*host, "src/host.rs"))
        .collect();
    for (at, host) in hosts.iter().enumerate() {
        for other in &hosts[at + 1..] {
            assert_ne!(host, other);
        }
    }
}

#[test]
fn a_workers_project_is_served_by_the_module_its_host_ships() {
    let module = include_str!("../../../lunarlight-moth-workers/worker.js");
    assert_eq!(text(StarterHost::Workers, "worker.js"), module);
}

#[test]
fn the_ignored_paths_are_the_built_projects() {
    assert_eq!(text(StarterHost::Tokio, ".gitignore"), "/target\n*.db\n");
    for host in StarterHost::ALL {
        assert!(
            text(*host, ".gitignore").starts_with("/target\n"),
            "{host:?}"
        );
    }
}

#[test]
fn a_name_is_written_as_the_package_and_as_the_crate() {
    for host in StarterHost::ALL {
        let starter = Starter::new("a-b_c", *host).unwrap();
        let text = |path: &str| {
            let mut files = starter.files().iter();
            let (_, text) = files.find(|(below, _)| below.as_str() == path).unwrap();
            text.clone()
        };
        assert!(text("a-b_c/Cargo.toml").contains("name = \"a-b_c\"\n"));
        assert!(text("a-b_c/src/lib.rs").contains("const NAME: &str = \"a-b_c\";\n"));
        assert!(text("a-b_c/tests/api.rs").contains("use a_b_c::{Context, app};\n"));
        for (path, text) in starter.files() {
            assert!(!text.contains("{{"), "{path:?} asks for a name still");
            assert!(!text.contains("field"), "{path:?} is named for another");
        }
    }
    let text = |host, path: &str| {
        let starter = Starter::new("a-b_c", host).unwrap();
        let mut files = starter.files().iter();
        let (_, text) = files.find(|(below, _)| below.as_str() == path).unwrap();
        text.clone()
    };
    let main = text(StarterHost::Tokio, "a-b_c/src/main.rs");
    assert!(main.contains("use a_b_c::{app, host, openapi};\n"));
    let main = text(StarterHost::Lambda, "a-b_c/src/main.rs");
    assert!(main.contains("use a_b_c::host;\n"));
    let main = text(StarterHost::Fastly, "a-b_c/src/main.rs");
    assert!(main.contains("    a_b_c::host::served();\n"));
    let table = text(StarterHost::Lambda, "a-b_c/src/host.rs");
    assert!(table.contains("const TABLE: &str = \"a-b_c\";\n"));
    let wrangler = text(StarterHost::Workers, "a-b_c/wrangler.toml");
    assert!(wrangler.contains("name = \"a-b_c\"\n"));
    assert!(wrangler.contains("/release/a_b_c.wasm "));
    let spin = text(StarterHost::Spin, "a-b_c/spin.toml");
    assert!(spin.contains("source = \"target/wasm32-wasip2/release/a_b_c.wasm\"\n"));
    let fastly = text(StarterHost::Fastly, "a-b_c/fastly.toml");
    assert!(fastly.contains("name = \"a-b_c\"\n"));
    assert!(fastly.contains("--bin a-b_c "));
}

#[test]
fn every_file_is_below_the_projects_own_directory() {
    let starter = starter();
    assert_eq!(starter.name(), "field-notes");
    let paths: Vec<&str> = starter
        .files()
        .iter()
        .map(|(path, _)| path.as_str())
        .collect();
    assert_eq!(paths, PATHS);
    for (path, _) in starter.files() {
        assert_eq!(
            path.segments().first().map(String::as_str),
            Some("field-notes")
        );
        assert_eq!(
            Below::with(path.as_str(), Names::Portable).as_ref(),
            Ok(path)
        );
    }
}

#[test]
fn a_name_a_crate_and_a_directory_take_is_taken() {
    let longest = "a".repeat(MOST_NAME_BYTES);
    let names = [
        "a",
        "notes",
        "field-notes",
        "field_notes",
        "a1",
        "z9-_",
        "a-",
        "console",
        "com10",
        "nulls",
        "fns",
        "tokio-notes",
        longest.as_str(),
    ];
    for name in names {
        let starter = Starter::new(name, StarterHost::Tokio);
        assert_eq!(starter.as_ref().map(Starter::name), Ok(name));
    }
}

#[test]
fn a_name_is_held_to_its_length() {
    assert_eq!(MOST_NAME_BYTES, 64);
    assert_eq!(refused(""), StarterError::Empty);
    for bytes in [65, 66, 300] {
        assert_eq!(refused(&"a".repeat(bytes)), StarterError::Long { bytes });
    }
    // Its bytes are counted, not its characters, and before anything of it
    // is read, so a long name is never said.
    assert_eq!(refused(&"é".repeat(33)), StarterError::Long { bytes: 66 });
    assert_eq!(refused(&"/".repeat(65)), StarterError::Long { bytes: 65 });
}

#[test]
fn a_name_starts_with_a_lowercase_letter() {
    for name in [
        "1notes", ".notes", "-notes", "_notes", "Notes", "/notes", "\\notes", " notes", "énotes",
        "..", ".", "/", "~",
    ] {
        let start = StarterError::Start {
            name: name.to_owned(),
        };
        assert_eq!(refused(name), start, "{name:?}");
    }
}

#[test]
fn a_name_holds_no_separator_and_nothing_a_crate_does_not() {
    for (name, at) in [
        ("field/notes", 5),
        ("field\\notes", 5),
        ("field notes", 5),
        ("field.notes", 5),
        ("fieldNotes", 5),
        ("field:notes", 5),
        ("a/../b", 1),
        ("a..", 1),
        ("notes/", 5),
        ("notes ", 5),
        ("notes.", 5),
        ("a\0b", 1),
        ("a\nb", 1),
        ("aé", 1),
        ("a*", 1),
        ("c:", 1),
    ] {
        let character = StarterError::Character {
            name: name.to_owned(),
            at,
        };
        assert_eq!(refused(name), character, "{name:?}");
    }
}

#[test]
fn a_name_is_no_word_of_rusts_and_no_crate_the_project_depends_on() {
    for name in [
        "fn",
        "self",
        "crate",
        "async",
        "test",
        "std",
        "build",
        "proc-macro",
        "proc_macro",
        "tokio",
        "http",
        "serde",
        "serde-json",
        "serde_json",
        "lunarlight-moth",
        "lunarlight_moth_tokio",
        "lunarlight-moth-workers",
        "lunarlight_moth_spin",
        "lunarlight-moth-lambda",
        "lunarlight-moth-fastly",
        "lunarlight-egress",
        "lunarlight-secret",
    ] {
        let reserved = StarterError::Reserved {
            name: name.to_owned(),
        };
        assert_eq!(refused(name), reserved, "{name:?}");
    }
    for taken in TAKEN {
        assert_eq!(refused(taken).kind(), "reserved", "{taken:?}");
    }
    assert!(TAKEN.is_sorted());
}

#[test]
fn every_crate_a_project_depends_on_is_taken() {
    for host in StarterHost::ALL {
        let manifest = text(*host, "Cargo.toml");
        let mut named = 0;
        for line in manifest.lines() {
            let Some((name, _)) = line.split_once(" = ") else {
                continue;
            };
            let listed = !line.starts_with("name")
                && !line.starts_with("version")
                && !line.starts_with("edition")
                && !line.starts_with("publish")
                && !line.starts_with("crate-type")
                && !line.starts_with("lto")
                && !line.starts_with("opt-level");
            if listed {
                let crate_name = name.replace('-', "_");
                assert!(TAKEN.contains(&crate_name.as_str()), "{host:?} {name}");
                named += 1;
            }
        }
        assert!(named >= 7, "{host:?} names {named} crates");
    }
}

#[test]
fn a_name_windows_gives_a_device_is_refused() {
    for name in [
        "con", "prn", "aux", "nul", "com0", "com1", "com9", "lpt1", "lpt9",
    ] {
        let unportable = StarterError::Unportable {
            name: name.to_owned(),
            why: lunarlight_files::Error::Unportable { at: 0 },
        };
        assert_eq!(refused(name), unportable, "{name:?}");
    }
}

#[test]
fn each_host_has_a_name() {
    assert_eq!(
        StarterHost::ALL,
        [
            StarterHost::Tokio,
            StarterHost::Workers,
            StarterHost::Spin,
            StarterHost::Lambda,
            StarterHost::Fastly,
        ]
    );
    assert_eq!(StarterHost::default(), StarterHost::Tokio);
    let names = ["tokio", "workers", "spin", "lambda", "fastly"];
    for (host, name) in StarterHost::ALL.iter().zip(names) {
        assert_eq!(host.name(), name);
        assert_eq!(StarterHost::named(name), Some(*host));
    }
    for other in ["", "Tokio", "deno", "tokio ", "worker", "Spin"] {
        assert_eq!(StarterHost::named(other), None, "{other:?}");
    }
}

#[test]
fn a_project_is_written_for_anybody_to_read() {
    let files = FakeFiles::new();
    let starter = starter();
    assert_eq!(answered(starter.write(&files, false)).unwrap(), Ok(()));
    assert_eq!(files.paths(), PATHS);
    for (path, text) in starter.files() {
        assert_eq!(files.kept(path), Some(Kept::SHARED));
        assert_eq!(files.writes(path), 1);
        let read = answered(files.read(path, u64::MAX)).unwrap();
        assert_eq!(read, Ok(Some(text.clone().into_bytes())));
    }
}

#[test]
fn nothing_is_written_into_a_directory_that_holds_something() {
    let files = FakeFiles::new();
    let occupied = StarterError::Occupied {
        name: "field-notes".to_owned(),
    };
    assert_eq!(
        answered(starter().write(&files, true)).unwrap(),
        Err(occupied)
    );
    assert_eq!(files.paths(), Vec::<String>::new());
}

#[test]
fn a_file_that_is_refused_ends_the_writing() {
    let files = FakeFiles::new();
    let starter = starter();
    let (first, _) = starter.files().first().unwrap();
    let full = FilesError::new(FilesErrorKind::Refused, first, "No space left on device");
    files.fail_next(full.clone());
    let unwritten = StarterError::Unwritten(full);
    assert_eq!(
        answered(starter.write(&files, false)).unwrap(),
        Err(unwritten)
    );
    assert_eq!(files.paths(), Vec::<String>::new());
}

#[test]
fn each_error_names_its_kind_and_what_it_was_given() {
    let name = || "no\ttes".to_owned();
    let path = Below::new("notes/Cargo.toml").unwrap();
    let errors = [
        (
            StarterError::Empty,
            "empty",
            "a project is named, and the name is empty",
        ),
        (
            StarterError::Long { bytes: 65 },
            "long",
            "the name is 65 bytes long, and a crate's name holds 64 at most",
        ),
        (
            StarterError::Start { name: name() },
            "start",
            "the name \"no\\ttes\" does not start with one of `a` to `z`, as a crate's name does",
        ),
        (
            StarterError::Character {
                name: name(),
                at: 2,
            },
            "character",
            "the name \"no\\ttes\" holds, at byte 2, something other than `a` to `z`, `0` to `9`, `-` and `_`",
        ),
        (
            StarterError::Reserved { name: name() },
            "reserved",
            "the name \"no\\ttes\" is a word of Rust's or of cargo's, or a crate the project depends on",
        ),
        (
            StarterError::Unportable {
                name: name(),
                why: lunarlight_files::Error::Unportable { at: 0 },
            },
            "unportable",
            "the name \"no\\ttes\" names no directory on every platform",
        ),
        (
            StarterError::Occupied { name: name() },
            "occupied",
            "the directory \"no\\ttes\" is there and holds something, and a project is written into a directory of its own",
        ),
        (
            StarterError::Unwritten(FilesError::new(FilesErrorKind::Refused, &path, "")),
            "unwritten",
            "a file of the project is not written",
        ),
    ];
    for (error, kind, said) in errors {
        assert_eq!(error.kind(), kind);
        assert_eq!(error.to_string(), said);
    }
}

#[test]
fn an_error_names_what_is_beneath_it() {
    let path = Below::new("notes/Cargo.toml").unwrap();
    let why = lunarlight_files::Error::Unportable { at: 0 };
    let refusal = FilesError::new(FilesErrorKind::Refused, &path, "Permission denied");
    let unportable = StarterError::Unportable {
        name: "con".to_owned(),
        why,
    };
    let unwritten = StarterError::Unwritten(refusal.clone());
    assert_eq!(
        unportable.source().map(ToString::to_string),
        Some(why.to_string())
    );
    assert_eq!(
        unwritten.source().map(ToString::to_string),
        Some(refusal.to_string())
    );
    let occupied = StarterError::Occupied {
        name: "notes".to_owned(),
    };
    assert!(occupied.source().is_none());
    assert!(StarterError::Empty.source().is_none());
}

#[test]
fn new_writes_the_project_and_says_each_file() {
    for args in [
        &["moth", "new", "field-notes"][..],
        &["moth", "new", "field-notes", "--host", "tokio"],
        &["moth", "new", "--host=tokio", "field-notes"],
    ] {
        let files = FakeFiles::new();
        let (outcome, asked) = run(args, &files, false);
        assert_eq!(outcome.err(), "");
        assert_eq!(outcome.code(), 0);
        let mut said: Vec<String> = PATHS.iter().map(|path| format!("wrote {path}\n")).collect();
        said.push("next: cd field-notes && cargo test\n".to_owned());
        assert_eq!(outcome.out(), said.concat());
        assert_eq!(asked, ["field-notes"]);
        assert_eq!(files.paths(), PATHS);
        let manifest = Below::new("field-notes/Cargo.toml").unwrap();
        let read = answered(files.read(&manifest, u64::MAX)).unwrap();
        let built = built!("lunarlight-moth-tokio", "Cargo.toml.txt");
        assert_eq!(read, Ok(Some(built.as_bytes().to_vec())));
    }
}

#[test]
fn new_writes_the_project_of_the_host_it_names() {
    for (host, built) in BUILT {
        let files = FakeFiles::new();
        let args = ["moth", "new", "field-notes", "--host", host.name()];
        let (outcome, asked) = run(&args, &files, false);
        assert_eq!(outcome.err(), "", "{host:?}");
        assert_eq!(outcome.code(), 0, "{host:?}");
        let paths: Vec<String> = built
            .iter()
            .map(|(path, _)| format!("field-notes/{path}"))
            .collect();
        assert_eq!(files.paths(), paths, "{host:?}");
        assert_eq!(asked, ["field-notes"]);
        for (path, file) in built {
            let path = Below::new(&format!("field-notes/{path}")).unwrap();
            let read = answered(files.read(&path, u64::MAX)).unwrap();
            assert_eq!(
                read,
                Ok(Some(file.as_bytes().to_vec())),
                "{host:?} {path:?}"
            );
        }
    }
}

#[test]
fn a_name_that_is_refused_is_asked_of_no_directory() {
    for (name, said) in [
        (
            "../notes",
            "error: the name \"../notes\" does not start with one of `a` to `z`, as a crate's name does\n",
        ),
        (
            "con",
            "error: the name \"con\" names no directory on every platform: segment 0 of the path is not a name every file system takes\n",
        ),
        ("", "error: a project is named, and the name is empty\n"),
    ] {
        let files = FakeFiles::new();
        let (outcome, asked) = run(&["moth", "new", name], &files, false);
        assert_eq!(outcome.code(), 2, "{name:?}");
        assert_eq!(outcome.out(), "");
        assert_eq!(outcome.err(), said);
        assert_eq!(asked, Vec::<String>::new());
        assert_eq!(files.paths(), Vec::<String>::new());
    }
}

#[test]
fn a_directory_that_holds_something_fails_the_command() {
    let files = FakeFiles::new();
    let (outcome, asked) = run(&["moth", "new", "field-notes"], &files, true);
    assert_eq!(outcome.code(), 1);
    assert_eq!(outcome.out(), "");
    assert_eq!(
        outcome.err(),
        "error the directory \"field-notes\" is there and holds something, and a project is written into a directory of its own\n"
    );
    assert_eq!(asked, ["field-notes"]);
    assert_eq!(files.paths(), Vec::<String>::new());
}

#[test]
fn a_file_that_is_refused_fails_the_command() {
    let files = FakeFiles::new();
    let path = Below::new("field-notes/.gitignore").unwrap();
    let full = FilesError::new(FilesErrorKind::Refused, &path, "No space left on device");
    files.fail_next(full.clone());
    let (outcome, _) = run(&["moth", "new", "field-notes"], &files, false);
    assert_eq!(outcome.code(), 1);
    assert_eq!(outcome.out(), "");
    assert_eq!(
        outcome.err(),
        format!("error a file of the project is not written: {full}\n")
    );
}

#[test]
fn a_command_line_that_is_not_the_programs_is_refused_as_clap_says() {
    let lines: [&[&str]; 6] = [
        &["moth"],
        &["moth", "new"],
        &["moth", "serve"],
        &["moth", "new", "field-notes", "--host", "deno"],
        &["moth", "new", "field-notes", "--host"],
        &["moth", "new", "field-notes", "other"],
    ];
    for args in lines {
        let files = FakeFiles::new();
        let (outcome, asked) = run(args, &files, false);
        assert_eq!(outcome.code(), 2, "{args:?}");
        assert_eq!(outcome.out(), "");
        assert_ne!(outcome.err(), "");
        assert_eq!(asked, Vec::<String>::new());
        assert_eq!(files.paths(), Vec::<String>::new());
    }
    let files = FakeFiles::new();
    let (unknown, _) = run(
        &["moth", "new", "field-notes", "--host", "deno"],
        &files,
        false,
    );
    assert!(unknown.err().contains("deno"), "{}", unknown.err());
    for host in StarterHost::ALL {
        assert!(unknown.err().contains(host.name()), "{}", unknown.err());
    }
}

#[test]
fn help_names_the_command_its_name_and_its_hosts() {
    let files = FakeFiles::new();
    let (help, _) = run(&["moth", "--help"], &files, false);
    assert_eq!(help.code(), 0);
    assert!(
        help.out().contains("Starts a project on Moth"),
        "{}",
        help.out()
    );
    assert!(help.out().contains("new"), "{}", help.out());
    let (new, _) = run(&["moth", "new", "--help"], &files, false);
    assert_eq!(new.code(), 0);
    for said in [
        "<NAME>",
        "--host <HOST>",
        "tokio",
        "workers",
        "spin",
        "lambda",
        "fastly",
        "The project's name",
    ] {
        assert!(new.out().contains(said), "{said}: {}", new.out());
    }
    assert_eq!(files.paths(), Vec::<String>::new());
}
