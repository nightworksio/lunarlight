//! Golden files that a test writes for itself: those that are refreshed, those
//! whose line endings git would rewrite, and directories too large to keep.
//!
//! Each test has a directory of its own under the target directory, and writes
//! the same files in every run, so what an earlier run left changes nothing.
//! The one that asks for a golden file to be made, where there was none, has a
//! directory of its own process.

#[cfg(test)]
mod golden {
    use std::fs;
    use std::path::{Path, PathBuf};

    use lunarlight_testkit::golden::Golden;
    use lunarlight_testkit::{RoundTrip, round_trip};

    /// A directory of `files` for the test `case`.
    fn scratch(case: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("lunarlight-testkit-golden")
            .join(case);
        for (name, bytes) in files {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        root
    }

    /// Text, given back as it was read.
    fn lines() -> impl RoundTrip<Value = Vec<u8>, Error = String> {
        round_trip(
            |bytes: &[u8]| Ok(bytes.to_vec()),
            |bytes: &Vec<u8>| Ok(bytes.clone()),
        )
    }

    /// Text, written with `\n` at the end of every line.
    fn unix() -> impl RoundTrip<Value = Vec<u8>, Error = String> {
        round_trip(
            |bytes: &[u8]| Ok(bytes.to_vec()),
            |bytes: &Vec<u8>| {
                Ok(bytes
                    .iter()
                    .copied()
                    .filter(|byte| *byte != b'\r')
                    .collect())
            },
        )
    }

    #[test]
    fn a_carriage_return_that_is_lost_is_shown() {
        let root = scratch("carriage", &[("crlf.txt", b"one\r\ntwo\r\n")]);
        let golden = Golden::new(&root).refreshing(false);
        assert_eq!(golden.check(&lines()).unwrap().fixtures(), 1);
        assert_eq!(
            golden.check(&unix()).unwrap_err().to_string(),
            format!(
                "the fixtures in `{}`: 1 of 1 fixtures failed\n\
                 - crlf.txt: it was written otherwise than it was read, at line 1, column 4:\n  \
                 expected \"one\\r\\n\"\n  written  \"one\\n\"",
                root.display()
            )
        );
    }

    #[test]
    fn a_stale_golden_file_is_refreshed_when_asked() {
        let root = scratch(
            "stale",
            &[
                ("crlf.txt", b"one\r\ntwo\r\n"),
                ("crlf.txt.golden", b"one\ntwo\nthree\n"),
            ],
        );
        let golden = Golden::new(&root);
        let stale = golden.clone().refreshing(false).check(&unix()).unwrap_err();
        assert!(
            stale.to_string().ends_with(
                "- crlf.txt: it was written otherwise than crlf.txt.golden, at line 3, column 1:\n  \
                 expected \"three\\n\"\n  written  nothing: the file has ended"
            ),
            "{stale}"
        );
        let refreshed = golden.clone().refreshing(true).check(&unix()).unwrap();
        assert_eq!(refreshed.refreshed(), ["crlf.txt.golden"]);
        assert_eq!(
            fs::read(root.join("crlf.txt.golden")).unwrap(),
            b"one\ntwo\n"
        );
        let checked = golden.refreshing(false).check(&unix()).unwrap();
        assert_eq!(
            (checked.fixtures(), checked.refreshed()),
            (1, [].as_slice())
        );
    }

    #[test]
    fn a_refresh_makes_the_golden_file_a_fixture_lacks() {
        // A name no earlier run gave, as the target's scratch directory
        // outlives a run where CI keeps the target, and a process's id comes
        // again in a fresh runner.
        let mut drawn = [0; 8];
        lunarlight_rand::Random::fill(&lunarlight_rand::SystemRandom, &mut drawn).unwrap();
        let case = format!("made-{:016x}", u64::from_le_bytes(drawn));
        let root = scratch(&case, &[("crlf.txt", b"one\r\n"), ("lf.txt", b"one\n")]);
        let refreshed = Golden::new(&root).refreshing(true).check(&unix()).unwrap();
        assert_eq!(
            refreshed.refreshed(),
            ["crlf.txt.golden"],
            "only where it differs"
        );
        assert_eq!(fs::read(root.join("crlf.txt.golden")).unwrap(), b"one\n");
        assert!(!root.join("lf.txt.golden").exists());
        let found = Golden::new(&root).fixtures().unwrap();
        assert_eq!(found[0].golden(), Some(b"one\n".as_slice()));
    }

    #[test]
    fn a_directory_may_be_sixteen_deep_and_no_deeper() {
        let deep = format!("{}x.txt", "d/".repeat(16));
        let root = scratch("deep", &[(&deep, b"x\n")]);
        let found = Golden::new(&root).fixtures().unwrap();
        assert_eq!(found[0].name(), deep);
        let deeper = format!("{}x.txt", "d/".repeat(17));
        let root = scratch("deeper", &[(&deeper, b"x\n")]);
        assert_eq!(
            Golden::new(&root).fixtures().unwrap_err().to_string(),
            format!(
                "the fixtures in `{}`: `{}` is more than 16 directories deep",
                root.display(),
                "d/".repeat(17).trim_end_matches('/')
            )
        );
    }

    #[test]
    fn a_directory_holds_at_most_4096_files() {
        let names: Vec<String> = (0..4096).map(|file| format!("{file:04}.txt")).collect();
        let files: Vec<(&str, &[u8])> = names
            .iter()
            .map(|name| (name.as_str(), b"x".as_slice()))
            .collect();
        let root = scratch("many", &files);
        assert_eq!(Golden::new(&root).fixtures().unwrap().len(), 4096);
        let root = scratch("too-many", &files);
        fs::write(root.join("4096.txt"), b"x").unwrap();
        assert_eq!(
            Golden::new(&root).fixtures().unwrap_err().to_string(),
            format!(
                "the fixtures in `{}`: it holds more than 4096 files",
                root.display()
            )
        );
    }

    #[test]
    fn twenty_failures_are_listed_and_the_rest_counted() {
        let names: Vec<String> = (0..22).map(|file| format!("{file:02}.txt")).collect();
        let files: Vec<(&str, &[u8])> = names
            .iter()
            .map(|name| (name.as_str(), b"\r".as_slice()))
            .collect();
        let root = scratch("listed", &files);
        let failures = Golden::new(&root)
            .refreshing(false)
            .check(&unix())
            .unwrap_err()
            .to_string();
        let listed: Vec<&str> = failures
            .lines()
            .filter(|line| line.starts_with("- "))
            .collect();
        assert_eq!(listed.len(), 21, "{failures}");
        assert!(listed[19].starts_with("- 19.txt: "), "{failures}");
        assert_eq!(listed[20], "- and 2 more");
        assert!(
            failures.contains(": 22 of 22 fixtures failed\n"),
            "{failures}"
        );
        let root = scratch("listed-all", &files[..20]);
        let failures = Golden::new(&root)
            .refreshing(false)
            .check(&unix())
            .unwrap_err()
            .to_string();
        assert!(!failures.contains("more"), "{failures}");
    }
}
