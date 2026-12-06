//! A component's vectors, read when its test runs.
//!
//! Each test writes a directory of its own under the target directory, the
//! same files in every run, so what an earlier run left changes nothing.

#[cfg(test)]
mod read {
    use std::fs;
    use std::path::{Path, PathBuf};

    use lunarlight_testkit::vectors::read;

    /// A directory of `files` for the test `case`.
    fn scratch(case: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("lunarlight-testkit-vectors")
            .join(case);
        for (name, bytes) in files {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, bytes).unwrap();
        }
        root
    }

    #[test]
    fn every_vector_is_read_by_its_case_in_order_and_nothing_else() {
        let directory = scratch(
            "every",
            &[
                ("map/crlf.json", b"{\"crlf\": true}"),
                ("a.json", b"{}"),
                ("map/deeper/one.json", b"[1]"),
                ("README.md", b"# not a vector"),
                (".hidden.json", b"not read"),
                ("notes.txt", b"not read"),
            ],
        );
        let vectors = read(&directory).unwrap();
        let read: Vec<(&str, &str)> = vectors
            .iter()
            .map(|(case, text)| (case.as_str(), text.as_str()))
            .collect();
        assert_eq!(
            read,
            [
                ("a", "{}"),
                ("map/crlf", "{\"crlf\": true}"),
                ("map/deeper/one", "[1]"),
            ]
        );
    }

    #[test]
    fn a_directory_without_vectors_reads_as_none() {
        let directory = scratch("none", &[("README.md", b"# nothing yet")]);
        assert_eq!(read(&directory).unwrap(), []);
    }

    #[test]
    fn a_vector_that_is_not_text_is_named() {
        let directory = scratch("binary", &[("bad.json", &[0xff, 0xfe])]);
        let error = read(&directory).unwrap_err().to_string();
        assert!(error.ends_with("`bad.json` is not UTF-8"), "{error}");
        assert!(error.contains("lunarlight-testkit-vectors"), "{error}");
    }

    #[test]
    fn a_directory_that_is_not_there_is_named() {
        let directory = scratch("gone", &[]).join("missing");
        let error = read(&directory).unwrap_err().to_string();
        assert!(error.contains("missing"), "{error}");
        assert!(error.contains("cannot be read"), "{error}");
    }
}
