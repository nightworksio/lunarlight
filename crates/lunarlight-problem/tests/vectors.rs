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
//! - `told/…`: `input` is `{ "problem", "words" }`, a problem whose three
//!   texts are sentences, each `{ "id", "english" }` with its `arguments` by
//!   their names, where it has them: a text, a list of texts, or a message
//!   within it, `{ "id", "arguments" }`. An `action` and a step's `name` may
//!   be one too, `declared` may have the `title_id` of the code's title, and
//!   `cause` is a problem written so, which led to this one.
//!   `words` is what the language of a reader has, a text by its id. In one,
//!   `{name}` stands for the argument of that name as the sentence's JSON has
//!   it: a list its texts with `, ` between them, a message its own words,
//!   and `null` the word `withheld`. `expect`
//!   is `{ "ok": { "text", "told", "whole" } }`: the document in English, the
//!   same in the words, or `null` where a part of it is not among them, and
//!   whether every part a person reads is a message. A language whose twin
//!   takes texts alone answers no case of it.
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
    use std::collections::BTreeMap;
    use std::time::Duration;

    use lunarlight_backoff::Backoff;
    use lunarlight_problem::{
        Came, Code, Declaration, FAILURE, MemberError, Problem, Remedy, Retry, Severity, State,
        Step, exits_with, explained, folded, means_something,
    };
    use lunarlight_said::{Argument, List, Message, Said, Sentence};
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
        title_id: Option<String>,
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
            let mut step = Step::new(self.name, came(&self.came));
            if let Some(word) = self.because {
                step = step.because(word);
            }
            if self.lasting == Some(true) {
                step = step.lasting();
            }
            step
        }
    }

    /// What a step came to, by the word the crate writes.
    fn came(word: &str) -> Came {
        let every = [Came::Done, Came::Skipped, Came::Failed, Came::NotReached];
        let named = every.into_iter().find(|came| came.as_str() == word);
        named.expect("a word of the crate's")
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

    /// A text a vector writes as one, or as the sentence it is.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Wording {
        Text(String),
        Sentence {
            id: String,
            english: String,
            #[serde(default)]
            arguments: BTreeMap<String, Value>,
        },
    }

    /// An argument as a vector writes one.
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Value {
        Text(String),
        List(Vec<String>),
        Message {
            id: String,
            arguments: BTreeMap<String, Value>,
        },
    }

    impl Value {
        fn argument(self) -> Argument<'static> {
            match self {
                Self::Text(text) => text.into(),
                Self::List(texts) => Argument::from(List::of(&texts)).into_owned(),
                Self::Message { id, arguments } => arguments
                    .into_iter()
                    .fold(Said::new(kept(id)), |said, (name, value)| {
                        said.public(kept(name), value.argument())
                    })
                    .into(),
            }
        }
    }

    /// `words` for what `said`, as JSON, says, each argument in its place.
    fn filled(words: &BTreeMap<String, String>, said: &Json) -> Option<String> {
        let text = words.get(said["id"].as_str().unwrap())?.clone();
        let arguments = said["arguments"].as_object().unwrap();
        arguments.iter().try_fold(text, |text, (name, value)| {
            let value = match value {
                Json::Null => "withheld".to_owned(),
                Json::String(text) => text.clone(),
                Json::Array(texts) => {
                    let texts: Vec<&str> = texts.iter().map(|one| one.as_str().unwrap()).collect();
                    texts.join(", ")
                }
                message => filled(words, message)?,
            };
            Some(text.replace(&format!("{{{name}}}"), &value))
        })
    }

    impl Wording {
        /// The sentence, which the case is to write.
        fn sentence(self) -> Sentence<'static> {
            match self {
                Self::Text(text) => panic!("{text} is no sentence"),
                Self::Sentence {
                    id,
                    english,
                    arguments,
                } => {
                    let message = arguments
                        .into_iter()
                        .fold(Message::new(kept(id), english), |message, (name, value)| {
                            message.public(kept(name), value.argument())
                        });
                    Sentence::of(message).expect("no argument of a vector is private")
                }
            }
        }
    }

    /// A problem whose texts are sentences, and the words of a language.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Telling {
        problem: Sayings,
        words: BTreeMap<String, String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Sayings {
        declared: Declared,
        what: Wording,
        means: Wording,
        todo: Wording,
        #[serde(default)]
        remedies: Vec<Doing>,
        #[serde(default)]
        steps: Vec<Named>,
        cause: Option<Box<Sayings>>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Doing {
        action: Wording,
        place: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Named {
        name: Wording,
        came: String,
    }

    /// What a problem says in English, and in the words of a language.
    fn told(telling: Telling) -> Json {
        let Telling { problem, words } = telling;
        let made = said(problem);
        let told =
            made.translated(&|said| filled(&words, &serde_json::from_str(&said.json()).unwrap()));
        json!({
            "text": made.document(),
            "told": told.map(|told| told.document()),
            "whole": made.is_told_whole(),
        })
    }

    /// The problem of sentences `problem`, with what led to it.
    fn said(problem: Sayings) -> Problem {
        let [what, means, todo] =
            [problem.what, problem.means, problem.todo].map(Wording::sentence);
        let mut made = Problem::saying(problem.declared.code(), &what, &means, &todo);
        for Doing { action, place } in problem.remedies {
            let remedy = match action {
                Wording::Text(text) => Remedy::new(text),
                sentence @ Wording::Sentence { .. } => Remedy::saying(&sentence.sentence()),
            };
            made = made.or_try(remedy.at(&place.unwrap_or_default()));
        }
        let steps = problem.steps.into_iter().map(|step| match step.name {
            Wording::Text(text) => Step::new(text, came(&step.came)),
            sentence @ Wording::Sentence { .. } => {
                Step::saying(&sentence.sentence(), came(&step.came))
            }
        });
        let made = made.with_steps(steps);
        match problem.cause {
            Some(cause) => made.caused_by(said(*cause)),
            None => made,
        }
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
                title_id: self.title_id.map(kept),
                docs: kept(self.docs),
                docs_id: None,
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
        Ok(json!({
            "wait_ms": wait,
            "said": retry.still_failing(input.attempt).map(|said| said.to_string()),
        }))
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
                    "said": one.times_said().map(|said| said.to_string()),
                })
            });
            Json::from(said.collect::<Vec<_>>())
        } else if case.starts_with("told/") {
            told(read(input))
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
