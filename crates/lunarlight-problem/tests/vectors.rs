//! The shared vectors of `vectors/problem/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A problem is written as `{ "declared", "what", "means", "todo" }`, with
//! `detail`, `retry_after_ms` and `cause` where it has them. `declared` is
//! its code as a registry declares it: `{ "code", "status", "title",
//! "docs", "index" }`, with `severity` (`"advisory"`, `"warning"`,
//! `"error"` or `"critical"`) and `exit` where they are not the code's
//! defaults, `"error"` and `1`. `retry_after_ms` is the wait before asking
//! again, in milliseconds. `cause` is a problem.
//!
//! - `document/…`: `input` is `{ "problem" }`. `expect` is
//!   `{ "ok": { "document", "exit" } }`: the problem document it serialises
//!   as, and what a process that ends on it exits with.
//! - `folded/…`: `input` is `{ "problems" }`, a list. `expect` is
//!   `{ "ok": [{ "code", "what", "times", "said" }] }`: one for each problem
//!   that is not the same as one before it, in the order they first came,
//!   with how many times it came and how that is said, or `null` where it
//!   came once.
//! - `declared/…`: `input` is a code as it is declared, as `declared` above
//!   is, without `index`. `expect` is `{ "ok": <bool> }`: whether what is
//!   declared about the code explains it and its exit code is a failure's.
//!
//! No case is refused, so no `expect` is an error.

#[cfg(test)]
mod directory {
    //! `vectors/problem/`, read when the test runs.

    /// Every vector of `vectors/problem/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/problem");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use lunarlight_problem::{
        Code, Declaration, FAILURE, Problem, Severity, exits_with, explained, folded,
    };
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::directory;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Json,
        expect: Json,
    }

    /// A code as a vector declares it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Declared {
        code: String,
        status: u16,
        title: String,
        docs: String,
        index: Option<String>,
        #[serde(default)]
        severity: Level,
        exit: Option<u8>,
    }

    #[derive(Deserialize, Default, Clone, Copy)]
    #[serde(rename_all = "lowercase")]
    enum Level {
        Advisory,
        Warning,
        #[default]
        Error,
        Critical,
    }

    impl From<Level> for Severity {
        fn from(level: Level) -> Self {
            match level {
                Level::Advisory => Self::Advisory,
                Level::Warning => Self::Warning,
                Level::Error => Self::Error,
                Level::Critical => Self::Critical,
            }
        }
    }

    /// A problem as a vector writes one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        declared: Declared,
        what: String,
        means: String,
        todo: String,
        detail: Option<String>,
        retry_after_ms: Option<u64>,
        cause: Option<Box<Written>>,
    }

    /// A string that lives as long as the test, as a declared code's do.
    fn kept(text: String) -> &'static str {
        Box::leak(text.into_boxed_str())
    }

    impl Declared {
        /// The code, declared as a registry declares it.
        fn code(self) -> Code {
            let declaration = Declaration {
                code: kept(self.code),
                status: self.status,
                severity: self.severity.into(),
                exit: self.exit.unwrap_or(FAILURE),
                title: kept(self.title),
                docs: kept(self.docs),
                index: kept(self.index.expect("a problem's code names its index")),
                retired: None,
            };
            Code::declared(Box::leak(Box::new(declaration)))
        }
    }

    impl Written {
        fn problem(self) -> Problem {
            let mut problem = Problem::new(self.declared.code(), self.what, self.means, self.todo);
            if let Some(detail) = self.detail {
                problem = problem.with_detail(&detail);
            }
            if let Some(wait) = self.retry_after_ms {
                problem = problem.with_retry_after(Duration::from_millis(wait));
            }
            if let Some(cause) = self.cause {
                problem = problem.caused_by(cause.problem());
            }
            problem
        }
    }

    fn read<T: for<'a> Deserialize<'a>>(input: Json) -> T {
        serde_json::from_value(input).unwrap()
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, mut input: Json) -> Json {
        let answered = if case.starts_with("document/") {
            let problem = read::<Written>(input["problem"].take()).problem();
            json!({ "document": problem, "exit": problem.exit() })
        } else if case.starts_with("folded/") {
            let written: Vec<Written> = read(input["problems"].take());
            let folded = folded(written.into_iter().map(Written::problem));
            let said = folded.iter().map(|one| {
                json!({
                    "code": one.problem().code().as_str(),
                    "what": one.problem().what(),
                    "times": one.times(),
                    "said": one.said(),
                })
            });
            Json::from(said.collect::<Vec<_>>())
        } else if case.starts_with("declared/") {
            let declared: Declared = read(input);
            let explains = explained(
                &declared.code,
                declared.status,
                &declared.title,
                &declared.docs,
            );
            Json::from(explains && exits_with(declared.exit.unwrap_or(FAILURE)))
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        json!({ "ok": answered })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "problem");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
