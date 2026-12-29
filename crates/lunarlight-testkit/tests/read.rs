//! A component's vectors, read when its test runs.
//!
//! Each test writes a directory of its own under the target directory, the
//! same files in every run, so what an earlier run left changes nothing.

#[cfg(test)]
mod read {
    use std::fs;
    use std::path::{Path, PathBuf};

    use lunarlight_testkit::vectors::{CRATE_ONLY, PASSED_OVER_BY, carried, files, read, shared};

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
    fn a_binding_passes_over_the_vectors_the_crate_alone_answers() {
        let marked = format!("alone/{CRATE_ONLY}");
        let deeper = format!("kept/deeper/{CRATE_ONLY}");
        let directory = scratch(
            "shared",
            &[
                ("kept/one.json", b"1"),
                ("kept/deeper/two.json", b"2"),
                (&deeper, b"# the crate's"),
                ("alone/three.json", b"3"),
                (&marked, b"# the crate's"),
                ("alonely/four.json", b"4"),
                ("kept/not-CRATE-ONLY.md", b"# a note"),
            ],
        );
        let every: Vec<String> = read(&directory)
            .unwrap()
            .into_iter()
            .map(|(case, _)| case)
            .collect();
        assert_eq!(
            every,
            ["alone/three", "alonely/four", "kept/deeper/two", "kept/one"]
        );
        let shared: Vec<String> = shared(&directory)
            .unwrap()
            .into_iter()
            .map(|(case, _)| case)
            .collect();
        assert_eq!(shared, ["alonely/four", "kept/one"]);
        assert!(shared_of("not-there").is_err());
    }

    #[test]
    fn a_carrier_passes_over_the_vectors_marked_for_it_alone() {
        let alone = format!("alone/{CRATE_ONLY}");
        let php = format!("apart/{PASSED_OVER_BY}PHP.md");
        let bridge = format!("bridged/{PASSED_OVER_BY}BRIDGE.md");
        let directory = scratch(
            "carried",
            &[
                ("kept/one.json", b"1"),
                ("alone/two.json", b"2"),
                (&alone, b"# the crate's"),
                ("apart/three.json", b"3"),
                (&php, b"# not PHP's"),
                ("bridged/four.json", b"4"),
                (&bridge, b"# not the bridge's"),
                ("apartment/five.json", b"5"),
            ],
        );
        let cases = |carrier: &str| -> Vec<String> {
            carried(&directory, carrier)
                .unwrap()
                .into_iter()
                .map(|(case, _)| case)
                .collect()
        };
        assert_eq!(cases("PHP"), ["apartment/five", "bridged/four", "kept/one"]);
        assert_eq!(
            cases("BRIDGE"),
            ["apart/three", "apartment/five", "kept/one"]
        );
        assert_eq!(
            cases("TS"),
            ["apart/three", "apartment/five", "bridged/four", "kept/one"]
        );
        let shared: Vec<String> = shared(&directory)
            .unwrap()
            .into_iter()
            .map(|(case, _)| case)
            .collect();
        assert_eq!(shared, cases("TS"), "no carrier's marker is every twin's");
        assert!(carried(directory.join("not-there"), "PHP").is_err());
    }

    /// What [`shared`] reads of a directory under the scratch root.
    fn shared_of(
        case: &str,
    ) -> Result<Vec<(String, String)>, lunarlight_testkit::vectors::Failures> {
        shared(
            Path::new(env!("CARGO_TARGET_TMPDIR"))
                .join("lunarlight-testkit-vectors")
                .join(case),
        )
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

    #[test]
    fn every_file_is_read_by_its_path_with_its_bytes() {
        let directory = scratch(
            "files",
            &[
                ("camt/export.xml", b"<Document/>"),
                ("camt/export.json", b"{}"),
                ("binary.bin", &[0xff, 0xfe]),
                (".hidden", b"not read"),
            ],
        );
        let read = files(&directory).unwrap();
        let paths: Vec<(&str, &[u8])> = read
            .iter()
            .map(|(path, bytes)| (path.as_str(), bytes.as_slice()))
            .collect();
        assert_eq!(
            paths,
            [
                ("binary.bin", &[0xff, 0xfe][..]),
                ("camt/export.json", b"{}"),
                ("camt/export.xml", b"<Document/>"),
            ]
        );
        let gone = files(directory.join("missing")).unwrap_err().to_string();
        assert!(gone.contains("cannot be read"), "{gone}");
    }
}
