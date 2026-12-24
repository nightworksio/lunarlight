//! `moth new` as the program runs it, the crate's example `moth`, over a
//! directory of the host's file system: the project written as the files
//! it holds, and a directory that holds something left as it is.

/// The program, which the example's `main` runs in the directory it is
/// started in, and a test in one of its own.
#[cfg(test)]
#[allow(
    dead_code,
    reason = "the program's `main` writes to the process's own streams, and is run by no test"
)]
#[path = "../examples/moth.rs"]
mod program;

#[cfg(test)]
mod new {
    use lunarlight_files::{Below, Files as _};
    use lunarlight_files_std::Directory;
    use lunarlight_moth_cli::{Starter, StarterHost};
    use lunarlight_testkit::{Scratch, answered};

    use super::program::run;

    const NEW: [&str; 3] = ["moth", "new", "field-notes"];

    /// The text of the file at `path` below `made`, where there is one.
    fn read(made: &Scratch, path: &str) -> Option<String> {
        let files = Directory::new(made.path());
        let path = Below::new(path).unwrap();
        let read = answered(files.read(&path, u64::MAX)).unwrap().unwrap();
        read.map(|bytes| String::from_utf8(bytes).unwrap())
    }

    /// Each file of the project is at its path below `made`, as `new`
    /// writes it.
    fn assert_written(made: &Scratch) {
        let starter = Starter::new("field-notes", StarterHost::Tokio).unwrap();
        assert_eq!(starter.files().len(), 8);
        for (path, text) in starter.files() {
            assert_eq!(read(made, path.as_str()).as_ref(), Some(text), "{path:?}");
        }
    }

    #[test]
    fn a_project_is_written_where_no_directory_is() {
        let made = Scratch::new("lunarlight-moth-cli-new").unwrap();
        let outcome = run(NEW, made.path()).unwrap();
        assert_eq!(outcome.err(), "");
        assert_eq!(outcome.code(), 0);
        assert!(
            outcome
                .out()
                .ends_with("next: cd field-notes && cargo test\n")
        );
        assert_written(&made);
    }

    #[test]
    #[expect(
        clippy::disallowed_methods,
        reason = "a test makes the empty directory it writes a project into"
    )]
    fn a_project_is_written_into_an_empty_directory() {
        let made = Scratch::new("lunarlight-moth-cli-new").unwrap();
        std::fs::create_dir(made.join("field-notes")).unwrap();
        let outcome = run(NEW, made.path()).unwrap();
        assert_eq!(outcome.err(), "");
        assert_eq!(outcome.code(), 0);
        assert_written(&made);
    }

    #[test]
    fn a_directory_that_holds_something_is_left_as_it_is() {
        let made = Scratch::new("lunarlight-moth-cli-new").unwrap();
        made.write("field-notes/Cargo.toml", "somebody's\n")
            .unwrap();
        let outcome = run(NEW, made.path()).unwrap();
        assert_eq!(outcome.code(), 1);
        assert_eq!(outcome.out(), "");
        assert_eq!(
            outcome.err(),
            "error the directory \"field-notes\" is there and holds something, and a project is written into a directory of its own\n"
        );
        let kept = read(&made, "field-notes/Cargo.toml");
        assert_eq!(kept.as_deref(), Some("somebody's\n"));
        assert_eq!(read(&made, "field-notes/src/lib.rs"), None);
    }

    #[test]
    fn a_file_of_the_projects_name_is_left_as_it_is() {
        let made = Scratch::new("lunarlight-moth-cli-new").unwrap();
        made.write("field-notes", "somebody's\n").unwrap();
        let outcome = run(NEW, made.path()).unwrap();
        assert_eq!(outcome.code(), 1);
        assert!(
            outcome.err().contains("is there and holds something"),
            "{}",
            outcome.err()
        );
        assert_eq!(read(&made, "field-notes").as_deref(), Some("somebody's\n"));
    }

    #[test]
    fn a_name_that_leaves_the_directory_writes_nothing() {
        let made = Scratch::new("lunarlight-moth-cli-new").unwrap();
        made.write("inner/kept", "").unwrap();
        for name in ["../field-notes", "/tmp/field-notes", "a/../../b", ".", ".."] {
            let outcome = run(["moth", "new", name], &made.join("inner")).unwrap();
            assert_eq!(outcome.code(), 2, "{name:?}");
            assert_eq!(outcome.out(), "");
        }
        assert_eq!(read(&made, "field-notes/Cargo.toml"), None);
        assert_eq!(read(&made, "b/Cargo.toml"), None);
        assert_eq!(read(&made, "inner/Cargo.toml"), None);
    }
}
