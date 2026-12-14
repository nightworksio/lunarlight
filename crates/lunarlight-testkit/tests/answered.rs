//! Every vector of a directory answered as one, each read as a vector.
//!
//! Each test writes a directory of its own under the target directory, the
//! same files in every run, so what an earlier run left changes nothing.

#[cfg(test)]
mod answered {
    use std::fs;
    use std::path::{Path, PathBuf};

    use serde_json::json;

    use lunarlight_testkit::vectors::{
        Bounds, SEAM, Vector, answer_vectors, answer_vectors_with, error_on_line, without_seams,
    };

    /// A directory of `files` for the test `case`, written afresh each run.
    fn scratch(case: &str, files: &[(&str, &str)]) -> PathBuf {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("lunarlight-testkit-answered")
            .join(case);
        for (name, text) in files {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }
        root
    }

    /// A vector of `double` at `case`, which doubles `input` into `expect`.
    fn doubled(case: &str, input: i64, expect: i64) -> String {
        json!({ "component": "double", "case": case, "input": input, "expect": expect }).to_string()
    }

    #[test]
    fn every_vector_is_handed_over_as_the_runner_s_own_types() {
        let directory = scratch(
            "every",
            &[
                ("two.json", &doubled("two", 2, 4)),
                ("deeper/three.json", &doubled("deeper/three", 3, 6)),
            ],
        );
        let mut seen = Vec::new();
        let answered = answer_vectors(&directory, "double", |vector: Vector<i64, i64>| {
            seen.push(vector.case.clone());
            (vector.expect, vector.input * 2)
        });
        assert_eq!(answered, Ok(2));
        assert_eq!(seen, ["deeper/three", "two"]);
    }

    #[test]
    fn a_vector_is_json_where_the_runner_names_no_type() {
        let directory = scratch("json", &[("two.json", &doubled("two", 2, 4))]);
        let answered = answer_vectors(&directory, "double", |vector: Vector| {
            (vector.expect, json!(vector.input.as_i64().unwrap() * 2))
        });
        assert_eq!(answered, Ok(1));
    }

    #[test]
    fn a_vector_out_of_its_place_or_its_format_is_answered_otherwise() {
        let directory = scratch(
            "refused",
            &[
                ("fine.json", &doubled("fine", 1, 2)),
                ("moved.json", &doubled("elsewhere", 1, 2)),
                (
                    "other.json",
                    &json!({ "component": "half", "case": "other", "input": 1, "expect": 2 })
                        .to_string(),
                ),
                (
                    "extra.json",
                    &json!({ "component": "double", "case": "extra", "input": 1, "expect": 2, "more": 0 })
                        .to_string(),
                ),
                ("wrong.json", &doubled("wrong", 1, 3)),
            ],
        );
        let failures = answer_vectors(&directory, "double", |vector: Vector<i64, i64>| {
            (vector.expect, vector.input * 2)
        })
        .unwrap_err()
        .to_string();
        assert!(
            failures.starts_with("4 of 5 cases were answered otherwise\n"),
            "{failures}"
        );
        assert!(
            failures.contains("\nextra\n  is no vector: unknown field `more`"),
            "{failures}"
        );
        assert!(
            failures.contains("\nmoved\n  says it is `elsewhere`, where it is `moved`"),
            "{failures}"
        );
        assert!(
            failures.contains("\nother\n  says it is of `half`, in the vectors of `double`"),
            "{failures}"
        );
        assert!(
            failures.contains("\nwrong\n<<< expected\n3\n>>>\n<<< answered\n2\n>>>"),
            "{failures}"
        );
        assert!(!failures.contains("fine"), "{failures}");
    }

    #[test]
    fn a_vector_is_read_as_the_runner_prepares_it_and_a_case_it_passes_over_is_not_counted() {
        let seamed =
            json!({ "component": "double", "case": "seamed", "input": "1<>2", "expect": "2<>4" });
        let directory = scratch(
            "prepared",
            &[
                ("seamed.json", &seamed.to_string()),
                ("later/three.json", &doubled("later/three", 3, 7)),
            ],
        );
        let mut handed = Vec::new();
        let answered = answer_vectors_with(
            &directory,
            "double",
            |case, text| {
                handed.push(case.to_owned());
                (!case.starts_with("later/")).then(|| without_seams(&text))
            },
            |vector: Vector<String, String>| {
                let input: i64 = vector.input.parse().unwrap();
                (vector.expect, (input * 2).to_string())
            },
        );
        assert_eq!(answered, Ok(1));
        assert_eq!(handed, ["later/three", "seamed"]);
    }

    #[test]
    fn a_runner_that_passes_over_every_case_answers_none() {
        let directory = scratch("passed", &[("two.json", &doubled("two", 2, 4))]);
        let none = answer_vectors_with(
            &directory,
            "double",
            |_, _| None,
            |vector: Vector| (vector.expect, vector.input),
        );
        assert_eq!(none.unwrap_err().to_string(), "there was no case to answer");
    }

    #[test]
    fn a_seam_is_taken_out_wherever_it_is() {
        assert_eq!(without_seams(r#"{"a<>b": "c<><>d"}"#), r#"{"ab": "cd"}"#);
        assert_eq!(without_seams("<"), "<");
        assert_eq!(SEAM, "<>");
    }

    #[test]
    fn a_directory_that_cannot_be_read_or_holds_no_vector_fails() {
        let missing =
            Path::new(env!("CARGO_TARGET_TMPDIR")).join("lunarlight-testkit-answered/not-there");
        let unread = answer_vectors(&missing, "double", |vector: Vector| {
            (vector.expect, vector.input)
        });
        assert!(unread.is_err());
        let empty = scratch("empty", &[("README.md", "# nothing yet")]);
        let none = answer_vectors(&empty, "double", |vector: Vector| {
            (vector.expect, vector.input)
        });
        assert_eq!(none.unwrap_err().to_string(), "there was no case to answer");
    }

    /// A reader's limits: the most bytes, then the deepest, each its own
    /// where it is not set.
    #[derive(Debug, PartialEq)]
    struct Limits(usize, usize);

    impl Default for Limits {
        fn default() -> Self {
            Self(1024, 16)
        }
    }

    #[test]
    fn the_bounds_a_vector_sets_are_set_on_the_reader_s_own_limits() {
        let set = |given| {
            Bounds::set(
                given,
                |limits: Limits, bytes| Limits(bytes, limits.1),
                |limits: Limits, depth| Limits(limits.0, depth),
            )
        };
        let given: Bounds = serde_json::from_value(json!({ "bytes": 64, "depth": 2 })).unwrap();
        assert_eq!(set(Some(given)), Limits(64, 2));
        assert_eq!(set(None), Limits(1024, 16));
    }

    #[test]
    fn a_refusal_names_its_line_only_where_it_is_on_one() {
        assert_eq!(
            error_on_line("syntax", Some(3)),
            json!({ "error": "syntax", "line": 3 })
        );
        assert_eq!(
            error_on_line("too_large", None),
            json!({ "error": "too_large" })
        );
    }
}
