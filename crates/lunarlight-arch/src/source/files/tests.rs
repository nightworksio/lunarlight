use super::*;

/// The marks of a file whose text is `text`.
fn marks(text: &str) -> Marks {
    Marks::of(&trees(text.parse().expect("the fixture is Rust")))
}

/// Where each of a package's files is.
fn paths(package: &Package) -> Vec<PathBuf> {
    all(package)
        .expect("every file is read")
        .into_iter()
        .map(|file| file.path)
        .collect()
}

#[test]
fn a_file_marks_the_modules_it_declares_for_tests_and_itself() {
    let declared = marks(
        "mod a;\n#[cfg(test)]\nmod tests;\n#[cfg(test)]\npub(crate) mod fakes;\nmod b {\n    #[cfg(test)]\n    mod nested;\n}\n#[cfg(test)]\nfn helper() {}\n",
    );
    assert_eq!(
        declared,
        Marks {
            modules: vec!["tests".to_owned(), "fakes".to_owned()],
            wholly: false,
        }
    );
    assert_eq!(
        marks("#![cfg(test)]\n#[cfg(test)]\nmod deeper;\n"),
        Marks {
            modules: vec!["deeper".to_owned()],
            wholly: true,
        }
    );
    assert_eq!(marks("#![forbid(unsafe_code)]\nmod a;\n"), Marks::default());
}

/// What a package ships is told from its tests by where a file is and by
/// what the files beside it mark, and each rule is handed the tokens.
#[test]
fn a_package_s_files_are_told_apart_once_read() {
    let scratch = lunarlight_testkit::Scratch::new("lunarlight-arch-files-told")
        .expect("the directory is made");
    for (path, text) in [
        ("src/a.rs", "#![cfg(test)]\n"),
        ("src/a/below.rs", "fn below() {}\n"),
        ("src/broken.rs", "fn a( {\n"),
        ("src/lib.rs", "#[cfg(test)]\nmod tests;\n"),
        ("src/tests.rs", "fn test() {}\n"),
        ("src/tests/more.rs", "fn more() {}\n"),
        ("tests/outside.rs", "fn outside() {}\n"),
    ] {
        scratch
            .write(&format!("crates/a/{path}"), text)
            .expect("the file is written");
    }
    let directory = scratch.join("crates/a");
    let package = Package {
        roots: vec![directory.join("src/lib.rs")],
        directory: directory.clone(),
        ..Package::default()
    };
    let told: Vec<(PathBuf, bool, bool)> = all(&package)
        .expect("every file is read")
        .into_iter()
        .map(|file| (file.path, file.tokens.is_empty(), file.shipped))
        .collect();
    let each = |path: &str, empty: bool, shipped: bool| (directory.join(path), empty, shipped);
    let mut expected = vec![
        each("src/a.rs", false, false),
        each("src/a/below.rs", false, false),
        each("src/broken.rs", true, true),
        each("src/lib.rs", false, true),
        each("src/tests.rs", false, false),
        each("src/tests/more.rs", false, false),
        each("tests/outside.rs", false, false),
    ];
    expected.sort();
    assert_eq!(told, expected);
    let ships: Vec<PathBuf> = shipped(&package)
        .expect("every file is read")
        .into_iter()
        .map(|file| file.path)
        .collect();
    assert_eq!(
        ships,
        [
            directory.join("src/broken.rs"),
            directory.join("src/lib.rs")
        ]
    );
}

/// A crate root outside the package's directory is read beside what lies
/// under it, and one inside it is read once.
#[test]
fn a_root_outside_the_directory_is_read_with_what_is_under_it() {
    let scratch = lunarlight_testkit::Scratch::new("lunarlight-arch-files-files")
        .expect("the directory is made");
    for path in ["crates/a/src/lib.rs", "shared/root.rs"] {
        scratch.write(path, "").expect("the file is written");
    }
    let directory = scratch.join("crates/a");
    let package = Package {
        roots: vec![directory.join("src/lib.rs"), scratch.join("shared/root.rs")],
        directory: directory.clone(),
        ..Package::default()
    };
    assert_eq!(
        paths(&package),
        [directory.join("src/lib.rs"), scratch.join("shared/root.rs")]
    );
}

/// A directory with a manifest of its own is a package to itself, and so
/// is a project a host's tests build, whose manifest is kept as
/// `Cargo.toml.txt`: neither is read with the package around it.
#[test]
fn a_package_within_the_directory_is_not_read_with_it() {
    let scratch = lunarlight_testkit::Scratch::new("lunarlight-arch-files-apart")
        .expect("the directory is made");
    for path in [
        "crates/a/src/lib.rs",
        "crates/a/tests/inner/Cargo.toml",
        "crates/a/tests/inner/src/lib.rs",
        "crates/a/tests/starter/notes/Cargo.toml.txt",
        "crates/a/tests/starter/notes/src/lib.rs",
        "crates/a/tests/starter.rs",
        "crates/a/target/debug/build.rs",
    ] {
        scratch.write(path, "").expect("the file is written");
    }
    let directory = scratch.join("crates/a");
    let package = Package {
        roots: vec![directory.join("src/lib.rs")],
        directory: directory.clone(),
        ..Package::default()
    };
    assert_eq!(
        paths(&package),
        [
            directory.join("src/lib.rs"),
            directory.join("tests/starter.rs")
        ]
    );
}
