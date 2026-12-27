//! The file of a crate's constants, held and written in a directory of each
//! test's own under the target directory, so that what an earlier run left
//! changes nothing.

#[cfg(test)]
mod tables {
    use std::fs;
    use std::path::{Path, PathBuf};

    use lunarlight_testkit::golden::REFRESH;
    use lunarlight_testkit::tables::{FILE, Held, Tables, limits};
    use serde_json::json;

    /// The directory of the test `case`, holding `kept` as the file when it
    /// is given. A test that needs the file not to be there names a case of
    /// its own process.
    fn scratch(case: &str, kept: Option<&str>) -> PathBuf {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("lunarlight-testkit-tables")
            .join(case);
        fs::create_dir_all(&root).unwrap();
        if let Some(text) = kept {
            fs::write(root.join(FILE), text).unwrap();
        }
        root
    }

    fn told(root: &Path, why: &str) -> String {
        format!("the tables in `{}`: {why}", root.join(FILE).display())
    }

    fn asked() -> String {
        format!("\nRun the test with {REFRESH}=1 to write it, and read the change in the diff.")
    }

    #[test]
    fn the_file_is_the_tables_written_with_their_names_in_order() {
        let root = scratch(
            "same",
            Some("{\n  \"A\": [\n    \"a\",\n    1\n  ],\n  \"B\": null\n}\n"),
        );
        let tables = Tables::new(&root).refreshing(false);
        assert_eq!(tables.path(), root.join("tables.json"));
        assert_eq!(
            tables.check(&json!({ "B": null, "A": ["a", 1] })),
            Ok(Held::Unchanged)
        );
    }

    #[test]
    fn a_file_with_a_name_of_its_own_is_held_as_the_tables_are() {
        let path = scratch("named", None).join("drawn.json");
        let tables = Tables::at(&path);
        assert_eq!(tables.path(), path);
        fs::write(&path, "[\n  1\n]\n").unwrap();
        assert_eq!(
            tables.refreshing(false).check(&json!([1])),
            Ok(Held::Unchanged)
        );
    }

    #[test]
    fn a_stale_file_is_named_with_the_first_line_that_differs() {
        let root = scratch("stale", Some("{\n  \"A\": 1\n}\n"));
        let failed = Tables::new(&root)
            .refreshing(false)
            .check(&json!({ "A": 2 }))
            .unwrap_err();
        assert_eq!(failed.kind(), "tables_failed");
        assert_eq!(
            failed.to_string(),
            told(
                &root,
                &format!(
                    "it is not what the constants are, at line 2, column 8:\n  \
                     expected \"  \\\"A\\\": 1\\n\"\n  written  \"  \\\"A\\\": 2\\n\"{}",
                    asked()
                )
            )
        );
        assert_eq!(format!("{failed:?}"), failed.to_string());
        assert_eq!(fs::read(root.join(FILE)).unwrap(), b"{\n  \"A\": 1\n}\n");
    }

    /// A case's name no earlier run gave: the target's scratch directory
    /// outlives a run where CI keeps the target, and a process's id comes
    /// again in a fresh runner, so a name of it may find what a run left.
    fn unmade(case: &str) -> String {
        let mut drawn = [0; 8];
        lunarlight_rand::Random::fill(&lunarlight_rand::SystemRandom, &mut drawn).unwrap();
        format!("{case}-{:016x}", u64::from_le_bytes(drawn))
    }

    #[test]
    fn a_file_that_is_not_there_is_named() {
        let root = scratch(&unmade("missing"), None);
        assert_eq!(
            Tables::new(&root)
                .refreshing(false)
                .check(&json!({}))
                .unwrap_err()
                .to_string(),
            told(&root, &format!("it is not there{}", asked()))
        );
        assert!(!root.join(FILE).exists());
    }

    #[test]
    fn a_refresh_writes_a_stale_file_and_one_that_is_not_there() {
        let stale = scratch("refreshed", Some("{}\n"));
        let missing = scratch(&unmade("made"), None);
        for root in [stale, missing] {
            let tables = Tables::new(&root).refreshing(true);
            assert_eq!(tables.check(&json!({ "A": 1 })), Ok(Held::Refreshed));
            assert_eq!(fs::read(root.join(FILE)).unwrap(), b"{\n  \"A\": 1\n}\n");
            assert_eq!(tables.check(&json!({ "A": 1 })), Ok(Held::Unchanged));
        }
    }

    #[test]
    fn a_file_that_cannot_be_read_or_written_is_an_error() {
        let root = scratch("directory", None);
        fs::create_dir_all(root.join(FILE)).unwrap();
        let unread = Tables::new(&root)
            .refreshing(true)
            .check(&json!({}))
            .unwrap_err();
        assert!(
            unread
                .to_string()
                .starts_with(&told(&root, "it cannot be read: ")),
            "{unread}"
        );
        let nowhere = root.join("nowhere");
        let unwritten = Tables::new(&nowhere)
            .refreshing(true)
            .check(&json!({}))
            .unwrap_err();
        assert!(
            unwritten
                .to_string()
                .starts_with(&told(&nowhere, "it was not written: ")),
            "{unwritten}"
        );
    }

    #[test]
    fn a_crate_s_default_limits_are_its_tables() {
        assert_eq!(
            limits(1024, 64),
            json!({ "LIMITS": { "bytes": 1024, "depth": 64 } })
        );
    }
}
