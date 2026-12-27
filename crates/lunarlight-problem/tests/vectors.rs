//! The shared vectors of `vectors/problem/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A problem is written as `{ "declared", "what", "means", "todo" }`, with
//! `detail`, `retry_after_ms`, `cause`, `members`, `state`, `todo_at`,
//! `remedies`, `steps` and `marking_detail` where it has them. `declared` is
//! its code as a registry declares it: `{ "code", "status", "title",
//! "docs", "index" }`, with `severity` (`"advisory"`, `"warning"`,
//! `"error"` or `"critical"`) and `exit` where they are not the code's
//! defaults, `"error"` and `1`, and with `means` where it says what a
//! problem with the code means. `retry_after_ms` is the wait before asking
//! again, in milliseconds. `cause` is a problem. `members` is a list of
//! its extension members in the order they are given, each `[name,
//! value]`, the value the JSON text it is given as.
//!
//! `state` is where it stands, by its word, and `todo_at` where its `todo`
//! is done. `remedies` is what else there is to do, each `{ "action" }`
//! with a `place` where it has one. `steps` is what each step of the work
//! it ended came to, each `{ "name", "came" }` with `because` and `lasting`
//! where it says them. `marking_detail` is whether its document is to say
//! that it has a detail.
//!
//! - `document/…`: `input` is `{ "problem" }`. `expect` is
//!   `{ "ok": { "document", "text", "exit" } }`: the problem document it
//!   writes, read back as JSON, the same document as the exact text it is
//!   written as, its escapes and the order of its members compared, and
//!   what a process that ends on it exits with. A problem that does not
//!   take a member of its `members`, or whose cause does not, is refused
//!   as `{ "error" }`, the kind of the member's refusal: `name`,
//!   `reserved`, `repeated`, `too_many`, `too_long`, `too_deep` or `json`.
//! - `folded/…`: `input` is `{ "problems" }`, a list. `expect` is
//!   `{ "ok": [{ "code", "what", "times", "said" }] }`: one for each problem
//!   that is not the same as one before it, in the order they first came,
//!   with how many times it came and how that is said, or `null` where it
//!   came once.
//! - `declared/…`: `input` is a code as it is declared, as `declared` above
//!   is, without `index`. `expect` is `{ "ok": <bool> }`: whether what is
//!   declared about the code explains it and its exit code is a failure's.
//! - `retry/…`: `input` is `{ "retry", "attempt", "draw" }`. `retry` is
//!   `{ "attempts" }`, with `backoff`, `{ "first_ms", "longest_ms",
//!   "jitter" }`, where it is not the default of 200 ms doubled to
//!   2^53 − 1 ms, unspread. `attempt` is how many attempts were made, and
//!   `draw` the two random bytes read big-endian that spread the wait, or
//!   `null`. `expect` is `{ "ok": { "wait_ms", "said" } }`: the wait before
//!   trying again, or `null` where there is none, and how the failure reads
//!   after `attempt` attempts, or `null`. A draw outside 16 bits is refused,
//!   `{ "error": "out_of_range" }`: Rust's type cannot hold it, and
//!   TypeScript refuses it when it is handed over.
//!
//! No other case is refused, so no other `expect` is an error.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use lunarlight_backoff::Backoff;
    use lunarlight_problem::{
        Came, Code, Declaration, FAILURE, MemberError, Problem, Remedy, Retry, Severity, State,
        Step, exits_with, explained, folded, means_something,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// A code as a vector declares it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Declared {
        code: String,
        status: u16,
        title: String,
        docs: String,
        index: Option<String>,
        severity: Option<String>,
        exit: Option<u8>,
        means: Option<String>,
    }

    /// The severity a vector names by its word, as the crate writes it, and
    /// the crate's default where it names none: the vectors hold the crate
    /// to the words every language spells.
    fn severity(word: Option<&str>) -> Severity {
        let every = [
            Severity::Advisory,
            Severity::Warning,
            Severity::Error,
            Severity::Critical,
        ];
        word.map_or_else(Severity::default, |word| {
            let named = every.into_iter().find(|severity| severity.as_str() == word);
            named.unwrap_or_else(|| panic!("{word}: no such severity"))
        })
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
        members: Option<Vec<(String, String)>>,
        state: Option<String>,
        todo_at: Option<String>,
        remedies: Option<Vec<Tried>>,
        steps: Option<Vec<Stepped>>,
        marking_detail: Option<bool>,
    }

    /// Something else to do, as a vector writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Tried {
        action: String,
        place: Option<String>,
    }

    /// A step as a vector writes one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Stepped {
        name: String,
        came: String,
        because: Option<String>,
        lasting: Option<bool>,
    }

    impl Tried {
        fn remedy(self) -> Remedy {
            let remedy = Remedy::new(self.action);
            match self.place {
                Some(place) => remedy.at(&place),
                None => remedy,
            }
        }
    }

    impl Stepped {
        /// The step, what it came to named by the word the crate writes.
        fn step(self) -> Step {
            let every = [Came::Done, Came::Skipped, Came::Failed, Came::NotReached];
            let came = every.into_iter().find(|came| came.as_str() == self.came);
            let mut step = Step::new(self.name, came.expect("a word of the crate's"));
            if let Some(word) = self.because {
                step = step.because(word);
            }
            if self.lasting == Some(true) {
                step = step.lasting();
            }
            step
        }
    }

    /// The state a vector names by its word, as the crate writes it.
    fn state(word: &str) -> State {
        let every = [
            State::Actionable,
            State::Guided,
            State::Remediable,
            State::Unknown,
            State::Suppressed,
        ];
        let named = every.into_iter().find(|state| state.as_str() == word);
        named.expect("a word of the crate's")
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
                severity: severity(self.severity.as_deref()),
                exit: self.exit.unwrap_or(FAILURE),
                title: kept(self.title),
                docs: kept(self.docs),
                means: self.means.map(kept),
                index: kept(self.index.expect("a problem's code names its index")),
                retired: None,
            };
            Code::declared(Box::leak(Box::new(declaration)))
        }
    }

    impl Written {
        /// The problem, or why it did not take a member.
        fn problem(self) -> Result<Problem, MemberError> {
            let mut problem = Problem::new(self.declared.code(), self.what, self.means, self.todo);
            if let Some(detail) = self.detail {
                problem = problem.with_detail(&detail);
            }
            if let Some(wait) = self.retry_after_ms {
                problem = problem.with_retry_after(Duration::from_millis(wait));
            }
            if let Some(cause) = self.cause {
                problem = problem.caused_by(cause.problem()?);
            }
            if let Some(word) = self.state {
                problem = problem.in_state(state(&word));
            }
            if let Some(place) = self.todo_at {
                problem = problem.todo_at(&place);
            }
            for tried in self.remedies.unwrap_or_default() {
                problem = problem.or_try(tried.remedy());
            }
            if let Some(steps) = self.steps {
                problem = problem.with_steps(steps.into_iter().map(Stepped::step));
            }
            if self.marking_detail == Some(true) {
                problem = problem.marking_detail();
            }
            for (name, value) in self.members.unwrap_or_default() {
                problem = problem.with_member(&name, &value)?;
            }
            Ok(problem)
        }
    }

    /// A retry as a vector writes one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Retried {
        retry: Tries,
        attempt: u32,
        draw: Option<u32>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Tries {
        attempts: u32,
        backoff: Option<Waits>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Waits {
        first_ms: u64,
        longest_ms: u64,
        jitter: bool,
    }

    /// What a retry answers, or the refusal of a draw outside 16 bits.
    fn retried(input: Retried) -> Result<Json, Json> {
        let backoff = input
            .retry
            .backoff
            .map_or(Retry::DEFAULT.backoff, |waits| Backoff {
                first: Duration::from_millis(waits.first_ms),
                longest: Duration::from_millis(waits.longest_ms),
                jitter: waits.jitter,
            });
        let retry = Retry {
            attempts: input.retry.attempts,
            backoff,
        };
        let draw = input
            .draw
            .map(u16::try_from)
            .transpose()
            .map_err(|_| json!({ "error": "out_of_range" }))?;
        let wait = retry
            .again(input.attempt, draw)
            .map(|wait| u64::try_from(wait.as_millis()).unwrap());
        Ok(json!({ "wait_ms": wait, "said": retry.said(input.attempt) }))
    }

    fn read<T: for<'a> Deserialize<'a>>(input: Json) -> T {
        serde_json::from_value(input).unwrap()
    }

    /// The answer to a vector of `case`, as a vector holds it.
    fn answer(case: &str, mut input: Json) -> Json {
        let answered = if case.starts_with("document/") {
            let problem = match read::<Written>(input["problem"].take()).problem() {
                Ok(problem) => problem,
                Err(refused) => return json!({ "error": refused.kind() }),
            };
            let text = problem.document();
            let document: Json = serde_json::from_str(&text).unwrap();
            json!({ "document": document, "text": text, "exit": problem.exit() })
        } else if case.starts_with("folded/") {
            let written: Vec<Written> = read(input["problems"].take());
            let problems = written.into_iter().map(|one| one.problem().unwrap());
            let folded = folded(problems);
            let said = folded.iter().map(|one| {
                json!({
                    "code": one.problem().code().as_str(),
                    "what": one.problem().what(),
                    "times": one.times(),
                    "said": one.said(),
                })
            });
            Json::from(said.collect::<Vec<_>>())
        } else if case.starts_with("retry/") {
            match retried(read(input)) {
                Ok(answered) => answered,
                Err(refused) => return refused,
            }
        } else if case.starts_with("declared/") {
            let declared: Declared = read(input);
            let explains = explained(
                &declared.code,
                declared.status,
                &declared.title,
                &declared.docs,
            );
            let means = means_something(declared.means.as_deref());
            Json::from(explains && means && exits_with(declared.exit.unwrap_or(FAILURE)))
        } else {
            panic!("{case} is no kind of case this runner knows");
        };
        json!({ "ok": answered })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/problem"),
            "problem",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
