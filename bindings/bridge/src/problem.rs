//! A problem and its document, its code with what is declared about it,
//! problems said once with how often they came, and how often to try and
//! how long to wait in between.
//!
//! A problem is written as JSON, its code declared beside it as a
//! registry declares one:
//!
//! ```text
//! { "declared": { "code": "ACME_E0001", "status": 409, "title": "…", "docs": "…",
//!                 "index": "https://acme.example/errors", "severity": "error", "exit": 1 },
//!   "what": "Order 7 shipped.", "means": "…", "todo": "…",
//!   "detail": "…", "retry_after_ms": 60000, "cause": { … },
//!   "state": "guided", "todo_at": "/orders/7",
//!   "remedies": [{ "action": "Call the carrier.", "place": "…" }],
//!   "steps": [{ "name": "label", "came": "failed", "because": "unreachable",
//!               "lasting": false }],
//!   "marking_detail": true, "members": [["errors", "[]"]] }
//! ```
//!
//! `severity` (`advisory`, `warning`, `error` or `critical`) and `exit` may
//! be left out for the code's defaults, `error` and 1, and `detail`,
//! `retry_after_ms` and `cause`, a problem, where it has none. A code that
//! does not explain itself, as [`explained`] reads one, is refused, as
//! `codes!` refuses to compile one. A declaration may say what the code
//! `means`, in a sentence that is not blank.
//!
//! `state` (`actionable`, which it is where it is left out, `guided`,
//! `remediable`, `unknown` or `suppressed`) is where the problem stands,
//! `todo_at` where its `todo` is done, `remedies` what else there is to do,
//! and `steps` what each step of the work it ended `came` to (`done`,
//! `skipped`, `failed` or `not_reached`). With `marking_detail` its document
//! says that it has a detail, where it has one. Each may be left out.
//!
//! `members` are its extension members, each a name and the JSON text of
//! its value, in the order the document writes them after its own. It may
//! be left out for none, and a member the crate refuses is refused by the
//! kind the crate names: `name`, `reserved`, `repeated`, `too_many`,
//! `too_long`, `too_deep` or `json`.
//!
//! A code is declared once in Rust, for as long as the program runs, and so
//! it is here: each declaration the bridge is handed is kept once for as
//! long as the process runs, and a problem of the same declaration is of
//! the same code. A registry is a few hundred codes of a few hundred bytes
//! each, and the bridge holds up to [`MOST_CODES`] of them, whose words
//! together are up to [`MOST_DECLARED_BYTES`] long: a host that declares a
//! code for every problem it makes, or declares one of any length, is
//! refused before it holds the process's memory.

use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use lunarlight_problem::{
    Came, Code, Declaration, FAILURE, Problem, Remedy, Retry, Severity, State, Step, exits_with,
    explained as explains, folded as said_once, means_something,
};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::failure::{Failure, read, written};
use crate::given::never_null;

/// The most declarations the bridge keeps. Each is kept for as long as the
/// process runs, as a declared code is, so a host that declares a code for
/// every problem it makes is refused before it holds the process's memory.
pub const MOST_CODES: usize = 10_000;

/// The most bytes the words of every declaration kept hold together: its
/// code, its title, its docs and its index. A count of declarations alone
/// would keep ten thousand of a megabyte each.
pub const MOST_DECLARED_BYTES: usize = 16 * 1024 * 1024;

/// Every declaration kept so far, and how many bytes their words hold.
static DECLARED: Mutex<Kept> = Mutex::new(Kept {
    declarations: Vec::new(),
    bytes: 0,
});

/// The declarations kept, and the bytes of their words together.
struct Kept {
    declarations: Vec<&'static Declaration>,
    bytes: usize,
}

/// A code as a registry declares it. A problem's names its index, and the
/// check of a declaration reads none.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Declared {
    code: String,
    status: u16,
    title: String,
    docs: String,
    #[serde(default, deserialize_with = "never_null")]
    index: Option<String>,
    #[serde(default)]
    severity: Level,
    #[serde(default, deserialize_with = "never_null")]
    exit: Option<u8>,
    #[serde(default, deserialize_with = "never_null")]
    means: Option<String>,
}

/// A severity, as every language spells it.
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

/// Where a problem stands, as every language spells it.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum Stands {
    Actionable,
    Guided,
    Remediable,
    Unknown,
    Suppressed,
}

impl From<Stands> for State {
    fn from(stands: Stands) -> Self {
        match stands {
            Stands::Actionable => Self::Actionable,
            Stands::Guided => Self::Guided,
            Stands::Remediable => Self::Remediable,
            Stands::Unknown => Self::Unknown,
            Stands::Suppressed => Self::Suppressed,
        }
    }
}

/// Something else to do, as a host writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tried {
    action: String,
    #[serde(default, deserialize_with = "never_null")]
    place: Option<String>,
}

impl From<Tried> for Remedy {
    fn from(tried: Tried) -> Self {
        let remedy = Self::new(tried.action);
        match tried.place {
            Some(place) => remedy.at(&place),
            None => remedy,
        }
    }
}

/// What a step came to, as every language spells it.
#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
enum CameTo {
    Done,
    Skipped,
    Failed,
    NotReached,
}

/// A step of the work a problem ended, as a host writes it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Stepped {
    name: String,
    came: CameTo,
    #[serde(default, deserialize_with = "never_null")]
    because: Option<String>,
    #[serde(default)]
    lasting: bool,
}

impl From<Stepped> for Step {
    fn from(stepped: Stepped) -> Self {
        let came = match stepped.came {
            CameTo::Done => Came::Done,
            CameTo::Skipped => Came::Skipped,
            CameTo::Failed => Came::Failed,
            CameTo::NotReached => Came::NotReached,
        };
        let mut step = Self::new(stepped.name, came);
        if let Some(word) = stepped.because {
            step = step.because(word);
        }
        if stepped.lasting {
            step.lasting()
        } else {
            step
        }
    }
}

/// A problem as a host writes one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Written {
    declared: Declared,
    what: String,
    means: String,
    todo: String,
    #[serde(default, deserialize_with = "never_null")]
    detail: Option<String>,
    #[serde(default, deserialize_with = "never_null")]
    retry_after_ms: Option<u64>,
    #[serde(default, deserialize_with = "never_null")]
    cause: Option<Box<Written>>,
    #[serde(default, deserialize_with = "never_null")]
    state: Option<Stands>,
    #[serde(default, deserialize_with = "never_null")]
    todo_at: Option<String>,
    #[serde(default)]
    remedies: Vec<Tried>,
    #[serde(default)]
    steps: Vec<Stepped>,
    #[serde(default)]
    marking_detail: bool,
    #[serde(default)]
    members: Vec<(String, String)>,
}

impl Written {
    /// The problem it writes, its code and each cause's declared, with
    /// its members given in their order after its cause is made.
    fn problem(self) -> Result<Problem, Failure> {
        let mut problem = Problem::new(code(self.declared)?, self.what, self.means, self.todo);
        if let Some(detail) = self.detail {
            problem = problem.with_detail(&detail);
        }
        if let Some(wait) = self.retry_after_ms {
            problem = problem.with_retry_after(Duration::from_millis(wait));
        }
        if let Some(cause) = self.cause {
            problem = problem.caused_by(cause.problem()?);
        }
        if let Some(state) = self.state {
            problem = problem.in_state(state.into());
        }
        if let Some(place) = self.todo_at {
            problem = problem.todo_at(&place);
        }
        for remedy in self.remedies {
            problem = problem.or_try(remedy.into());
        }
        if !self.steps.is_empty() {
            problem = problem.with_steps(self.steps.into_iter().map(Step::from));
        }
        if self.marking_detail {
            problem = problem.marking_detail();
        }
        for (name, value) in &self.members {
            problem = problem
                .with_member(name, value)
                .map_err(|refused| Failure::new(refused.kind(), refused).said_by(&refused))?;
        }
        Ok(problem)
    }
}

/// The code `declared` declares, kept once for as long as the process
/// runs.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where it does not explain itself,
/// [`MOST_CODES`] others are kept already, or its words would take those
/// kept past [`MOST_DECLARED_BYTES`].
fn code(declared: Declared) -> Result<Code, Failure> {
    let exit = declared.exit.unwrap_or(FAILURE);
    let severity = Severity::from(declared.severity);
    if !(explains(
        &declared.code,
        declared.status,
        &declared.title,
        &declared.docs,
    ) && exits_with(exit)
        && means_something(declared.means.as_deref()))
    {
        return Err(Failure::new(
            Failure::REQUEST,
            "the code does not explain itself, or exits with no failure's code",
        ));
    }
    let index = declared.index.ok_or_else(|| {
        Failure::new(
            Failure::REQUEST,
            "a problem's code names the index it is in",
        )
    })?;
    // Nothing that holds the lock can panic, so a poisoned lock holds what
    // it held.
    let mut kept = DECLARED.lock().unwrap_or_else(PoisonError::into_inner);
    let found = kept.declarations.iter().find(|held| {
        held.code == declared.code
            && held.status == declared.status
            && held.severity == severity
            && held.exit == exit
            && held.title == declared.title
            && held.docs == declared.docs
            && held.means == declared.means.as_deref()
            && held.index == index
    });
    if let Some(held) = found {
        return Ok(Code::declared(held));
    }
    let words = [&declared.code, &declared.title, &declared.docs, &index]
        .into_iter()
        .chain(&declared.means)
        .map(String::len)
        .fold(0_usize, usize::saturating_add);
    let bytes = kept.room(words)?;
    let held: &'static Declaration = Box::leak(Box::new(Declaration {
        code: kept_for_good(declared.code),
        status: declared.status,
        severity,
        exit,
        title: kept_for_good(declared.title),
        title_id: None,
        docs: kept_for_good(declared.docs),
        docs_id: None,
        means: declared.means.map(kept_for_good),
        index: kept_for_good(index),
        retired: None,
    }));
    kept.declarations.push(held);
    kept.bytes = bytes;
    Ok(Code::declared(held))
}

impl Kept {
    /// The bytes the words kept come to with a declaration of `words` bytes
    /// more, where there is room for it.
    ///
    /// # Errors
    ///
    /// A [`Failure`] of kind `request` where [`MOST_CODES`] are kept
    /// already, or the words would be past [`MOST_DECLARED_BYTES`].
    fn room(&self, words: usize) -> Result<usize, Failure> {
        if self.declarations.len() >= MOST_CODES {
            return Err(Failure::new(
                Failure::REQUEST,
                format_args!("the bridge keeps {MOST_CODES} codes, and every one is kept already"),
            ));
        }
        let bytes = self.bytes.saturating_add(words);
        if bytes > MOST_DECLARED_BYTES {
            return Err(Failure::new(
                Failure::REQUEST,
                format_args!(
                    "the words the bridge keeps would be past {MOST_DECLARED_BYTES} bytes"
                ),
            ));
        }
        Ok(bytes)
    }
}

/// `text`, kept for as long as the process runs, as a declared code's
/// words are.
fn kept_for_good(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// The problem `problem` writes, as its document, and what a process that
/// ends on it exits with: `{ "document": { … }, "exit": 1 }`.
///
/// The document is RFC 9457's, with the members the crate writes: `type`,
/// `title`, `status`, `detail` (what happened), `code`, `means`, `todo`,
/// `severity`, and `retry_after` and `cause` where it has them, and then
/// its extension members. Its `detail` here is no member of it: it is for
/// whoever runs the service.
/// It is the crate's own text, its escapes and the order of its members
/// as every language writes them: a value of JSON made of it would write
/// its members in the order of their keys.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `problem` is not JSON of the shape
/// above, or a code of it is refused, and one of the kind the crate names
/// where a member of it is refused.
pub fn document(problem: &str) -> Result<String, Failure> {
    let problem = read::<Written>(problem)?.problem()?;
    Ok(format!(
        "{{\"document\":{},\"exit\":{}}}",
        problem.document(),
        problem.exit()
    ))
}

/// The problems `problems`, a JSON list of them, each said once, in the
/// order they first came: `[{ "code", "what", "times", "said" }]`, where
/// `said` is how often it came, in words, or `null` where it came once. Two
/// are the same where their code and what happened are.
///
/// # Errors
///
/// As [`document`].
pub fn folded(problems: &str) -> Result<String, Failure> {
    let given: Vec<Written> = read(problems)?;
    let problems = given
        .into_iter()
        .map(Written::problem)
        .collect::<Result<Vec<_>, _>>()?;
    let said: Vec<Value> = said_once(problems)
        .iter()
        .map(|once| {
            json!({
                "code": once.problem().code().as_str(),
                "what": once.problem().what(),
                "times": once.times(),
                "said": once.times_said().map(|said| said.to_string()),
            })
        })
        .collect();
    Ok(written(&said))
}

/// Whether what `declared` declares about a code, `{ "code", "status",
/// "title", "docs", "severity", "exit", "means" }` without its index, explains it,
/// and its exit is a failure's: what `codes!` refuses to compile otherwise.
///
/// # Errors
///
/// A [`Failure`] of kind `request` where `declared` is not JSON of that
/// shape.
pub fn explained(declared: &str) -> Result<bool, Failure> {
    let declared: Declared = read(declared)?;
    if declared.index.is_some() {
        return Err(Failure::new(
            Failure::REQUEST,
            "a declaration is checked without the index it is in",
        ));
    }
    Ok(explains(
        &declared.code,
        declared.status,
        &declared.title,
        &declared.docs,
    ) && exits_with(declared.exit.unwrap_or(FAILURE))
        && means_something(declared.means.as_deref()))
}

/// How often to try, and how long to wait in between.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Retried {
    retry: Tries,
    attempt: u32,
    draw: Option<u64>,
}

/// The tries, and the waits where they are not the default.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tries {
    attempts: u32,
    #[serde(default, deserialize_with = "never_null")]
    backoff: Option<Waits>,
}

/// The waits between tries.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Waits {
    first_ms: u64,
    longest_ms: u64,
    jitter: bool,
}

/// What a retry comes to after `attempt` attempts, `{ "retry", "attempt",
/// "draw" }` as JSON: `retry` is `{ "attempts" }`, with `backoff`,
/// `{ "first_ms", "longest_ms", "jitter" }`, where it is not the default
/// of 200 ms doubled to 2^53 − 1 ms, unspread, and `draw` the two random
/// bytes read big-endian that spread a jittered wait, or `null`.
///
/// It answers `{ "wait_ms", "said" }`: the wait before trying again, or
/// `null` where there is none, and how the failure reads after `attempt`
/// attempts, or `null`.
///
/// # Errors
///
/// A [`Failure`] of kind `out_of_range` where `draw` is past 16 bits, and
/// of kind `request` where `retry` is not JSON of the shape above.
pub fn retry(retry: &str) -> Result<String, Failure> {
    let given: Retried = read(retry)?;
    let mut tries = Retry {
        attempts: given.retry.attempts,
        ..Retry::DEFAULT
    };
    if let Some(waits) = given.retry.backoff {
        tries.backoff.first = Duration::from_millis(waits.first_ms);
        tries.backoff.longest = Duration::from_millis(waits.longest_ms);
        tries.backoff.jitter = waits.jitter;
    }
    let draw = given
        .draw
        .map(u16::try_from)
        .transpose()
        .map_err(|_| Failure::new("out_of_range", "a draw is two bytes, from 0 to 65535"))?;
    let wait = tries
        .again(given.attempt, draw)
        .map(|wait| u64::try_from(wait.as_millis()).unwrap_or(u64::MAX));
    Ok(written(
        &json!({ "wait_ms": wait, "said": tries.still_failing(given.attempt).map(|said| said.to_string()) }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn declared(code: &str) -> Value {
        json!({
            "code": code,
            "status": 409,
            "title": "The order has already shipped",
            "docs": "Return it instead.",
            "index": "https://acme.example/errors",
        })
    }

    fn problem(code: &str, what: &str) -> Value {
        json!({ "declared": declared(code), "what": what, "means": "m", "todo": "t" })
    }

    fn answer(text: &str) -> Value {
        serde_json::from_str(text).unwrap()
    }

    #[test]
    fn a_problem_is_its_document_and_the_exit_its_code_declares() {
        let mut given = problem("ACME_E0001", "Order 7 shipped.");
        given["declared"]["severity"] = json!("critical");
        given["declared"]["exit"] = json!(4);
        given["detail"] = json!("the carrier timed out");
        given["retry_after_ms"] = json!(1500);
        given["cause"] = problem("ACME_E0002", "Closed.");
        let answered = answer(&document(&given.to_string()).unwrap());
        assert_eq!(answered["exit"], 4);
        let shown = &answered["document"];
        assert_eq!(shown["type"], "https://acme.example/errors#acme_e0001");
        assert_eq!(shown["severity"], "critical");
        assert_eq!(shown["retry_after"], 2);
        assert_eq!(shown["detail"], "Order 7 shipped.");
        assert_eq!(shown["cause"]["code"], "ACME_E0002");
        assert_eq!(shown["cause"]["severity"], "error");
        assert!(shown["cause"].get("cause").is_none());
        let plain = answer(&document(&problem("ACME_E0003", "x").to_string()).unwrap());
        assert_eq!(plain["exit"], 1);
        assert!(plain["document"].get("retry_after").is_none());
        // The crate's own text, its members in its order, and not in the
        // order of their keys.
        let text = document(&problem("ACME_E0003", "x").to_string()).unwrap();
        assert!(
            text.starts_with(
                r#"{"document":{"type":"https://acme.example/errors#acme_e0003","title""#
            ),
            "{text}"
        );
        assert!(text.ends_with(r#""severity":"error"},"exit":1}"#), "{text}");
    }

    #[test]
    fn a_problem_says_where_it_stands_what_else_to_do_and_what_each_step_came_to() {
        for state in ["guided", "remediable", "unknown", "suppressed"] {
            let mut given = problem("ACME_E0003", "x");
            given["state"] = json!(state);
            let answered = answer(&document(&given.to_string()).unwrap());
            assert_eq!(answered["document"]["state"], state);
        }
        let mut given = problem("ACME_E0003", "x");
        given["state"] = json!("actionable");
        given["todo_at"] = json!("/orders");
        given["remedies"] = json!([{ "action": "a" }, { "action": "b", "place": "p" }]);
        given["steps"] = json!([
            { "name": "1", "came": "done", "lasting": true },
            { "name": "2", "came": "skipped" },
            { "name": "3", "came": "failed", "because": "late" },
            { "name": "4", "came": "not_reached", "lasting": false },
        ]);
        given["marking_detail"] = json!(true);
        given["detail"] = json!("d");
        let answered = answer(&document(&given.to_string()).unwrap());
        let shown = &answered["document"];
        assert_eq!(shown.get("state"), None);
        assert_eq!(
            shown["remedies"],
            json!([{ "action": "t", "place": "/orders" }, { "action": "a" }, { "action": "b", "place": "p" }])
        );
        assert_eq!(
            shown["steps"],
            json!([
                { "name": "1", "came": "done", "lasting": true },
                { "name": "2", "came": "skipped" },
                { "name": "3", "came": "failed", "because": "late" },
                { "name": "4", "came": "not_reached" },
            ])
        );
        assert_eq!(shown["detail_withheld"], true);
        given["state"] = json!("lost");
        assert_eq!(document(&given.to_string()).unwrap_err().kind, "request");
    }

    #[test]
    fn what_a_code_means_is_part_of_its_declaration_and_is_not_blank() {
        let mut given = problem("ACME_E0004", "x");
        given["declared"]["means"] = json!("It is late.");
        assert!(document(&given.to_string()).is_ok());
        given["declared"]["means"] = json!(" ");
        assert_eq!(document(&given.to_string()).unwrap_err().kind, "request");
        let mut declared = declared("ACME_E0004");
        declared.as_object_mut().unwrap().remove("index");
        for (means, explains) in [("It is late.", true), ("\t", false)] {
            declared["means"] = json!(means);
            assert_eq!(explained(&declared.to_string()), Ok(explains));
        }
    }

    #[test]
    fn members_are_written_after_the_document_s_own_in_the_order_given() {
        let mut given = problem("ACME_E0003", "x");
        given["members"] = json!([["errors", "[ 1 ]"], ["at", "\"/a\""]]);
        given["cause"] = problem("ACME_E0002", "Closed.");
        given["cause"]["members"] = json!([["opens", "8"]]);
        let text = document(&given.to_string()).unwrap();
        assert!(
            text.ends_with(r#","errors":[ 1 ],"at":"/a"},"exit":1}"#),
            "{text}"
        );
        assert_eq!(answer(&text)["document"]["cause"]["opens"], 8);
        given["members"] = json!([]);
        let none = document(&given.to_string()).unwrap();
        assert!(none.ends_with(r#""opens":8}},"exit":1}"#), "{none}");
    }

    #[test]
    fn a_member_the_crate_refuses_is_refused_by_the_kind_it_names() {
        for (members, kind) in [
            (json!([["1st", "1"]]), "name"),
            (json!([["status", "1"]]), "reserved"),
            (json!([["a", "1"], ["a", "2"]]), "repeated"),
            (json!([["a", "{"]]), "json"),
            (json!([["a"]]), "request"),
            (json!({ "a": "1" }), "request"),
        ] {
            let mut given = problem("ACME_E0003", "x");
            given["members"] = members;
            let refused = document(&given.to_string()).unwrap_err();
            assert_eq!(refused.kind, kind, "{given}");
            let mut caused = problem("ACME_E0003", "x");
            caused["cause"] = given;
            assert_eq!(document(&caused.to_string()).unwrap_err().kind, kind);
        }
        let mut folding = problem("ACME_E0003", "x");
        folding["members"] = json!([["status", "1"]]);
        let refused = folded(&json!([folding]).to_string()).unwrap_err();
        assert_eq!(refused.kind, "reserved");
    }

    #[test]
    fn a_code_that_does_not_explain_itself_is_refused() {
        for (field, value) in [
            ("code", json!("A B")),
            ("status", json!(200)),
            ("title", json!(" ")),
            ("docs", json!("")),
            ("exit", json!(126)),
            ("exit", json!(0)),
        ] {
            let mut given = problem("ACME_E0001", "x");
            given["declared"][field] = value;
            let refused = document(&given.to_string()).unwrap_err();
            assert_eq!(refused.kind, "request", "{field}");
            assert_eq!(
                refused.message,
                "the code does not explain itself, or exits with no failure's code"
            );
            let mut cause = problem("ACME_E0004", "y");
            cause["cause"] = given;
            assert_eq!(document(&cause.to_string()).unwrap_err().kind, "request");
        }
        assert_eq!(document("{}").unwrap_err().kind, "request");
        let mut unplaced = problem("ACME_E0001", "x");
        unplaced["declared"]
            .as_object_mut()
            .unwrap()
            .remove("index");
        let refused = document(&unplaced.to_string()).unwrap_err();
        assert_eq!(refused.message, "a problem's code names the index it is in");
    }

    #[test]
    fn a_declaration_whose_words_are_past_what_the_bridge_keeps_is_refused() {
        let mut given = problem("ACME_E0200", "x");
        let long = "a".repeat(MOST_DECLARED_BYTES);
        given["declared"]["index"] = json!(format!("https://acme.example/{long}"));
        let refused = document(&given.to_string()).unwrap_err();
        assert_eq!(refused.kind, "request");
        assert!(
            refused.message.starts_with("the words the bridge keeps"),
            "{refused}"
        );
        // The one refused is not kept, and a short one after it is.
        assert!(document(&problem("ACME_E0201", "x").to_string()).is_ok());
    }

    #[test]
    fn past_the_most_codes_there_is_room_for_none() {
        let held: &'static Declaration = Box::leak(Box::new(Declaration {
            code: "ACME_E0300",
            status: 409,
            severity: Severity::Error,
            exit: FAILURE,
            title: "t",
            title_id: None,
            docs: "d",
            docs_id: None,
            means: None,
            index: "https://acme.example/errors",
            retired: None,
        }));
        let mut kept = Kept {
            declarations: vec![held; MOST_CODES - 1],
            bytes: 0,
        };
        assert_eq!(kept.room(4), Ok(4));
        kept.declarations.push(held);
        let refused = kept.room(4).unwrap_err();
        assert_eq!(
            (refused.kind, refused.message.as_str()),
            (
                "request",
                "the bridge keeps 10000 codes, and every one is kept already"
            )
        );
    }

    #[test]
    fn the_words_kept_may_come_to_sixteen_mebibytes_and_no_byte_more() {
        let kept = Kept {
            declarations: Vec::new(),
            bytes: 16_777_216 - 4,
        };
        assert_eq!(kept.room(4), Ok(16_777_216));
        let refused = kept.room(5).unwrap_err();
        assert_eq!(
            (refused.kind, refused.message.as_str()),
            (
                "request",
                "the words the bridge keeps would be past 16777216 bytes"
            )
        );
    }

    #[test]
    fn a_declaration_is_kept_once_and_the_same_one_is_the_same_code() {
        let twice = |given: Value| {
            let first = read::<Written>(&given.to_string())
                .unwrap()
                .problem()
                .unwrap();
            let again = read::<Written>(&given.to_string())
                .unwrap()
                .problem()
                .unwrap();
            assert!(std::ptr::eq(
                first.code().declaration(),
                again.code().declaration()
            ));
            first
        };
        let one = twice(problem("ACME_E0100", "x"));
        for (field, value) in [
            ("status", json!(410)),
            ("severity", json!("warning")),
            ("exit", json!(5)),
            ("title", json!("Another title")),
            ("docs", json!("Other docs.")),
            ("index", json!("https://other.example/errors")),
            ("code", json!("ACME_E0101")),
        ] {
            let mut given = problem("ACME_E0100", "x");
            given["declared"][field] = value;
            let other = twice(given);
            assert_ne!(one.code(), other.code(), "{field}");
        }
    }

    #[test]
    fn problems_are_said_once_each_with_how_often_they_came() {
        let given = json!([
            problem("ACME_E0001", "a"),
            problem("ACME_E0002", "b"),
            problem("ACME_E0001", "a"),
        ]);
        assert_eq!(
            answer(&folded(&given.to_string()).unwrap()),
            json!([
                { "code": "ACME_E0001", "what": "a", "times": 2, "said": "this happened 2 times" },
                { "code": "ACME_E0002", "what": "b", "times": 1, "said": null },
            ])
        );
        let mut refused = problem("ACME_E0001", "a");
        refused["declared"]["status"] = json!(200);
        let refused = json!([problem("ACME_E0001", "a"), refused]);
        assert_eq!(folded(&refused.to_string()).unwrap_err().kind, "request");
        assert_eq!(folded("{}").unwrap_err().kind, "request");
    }

    #[test]
    fn a_declaration_explains_its_code_or_does_not() {
        let checked = |given: Value| explained(&given.to_string());
        let plain = json!({ "code": "A-1_b", "status": 400, "title": "t", "docs": "d" });
        assert_eq!(checked(plain.clone()), Ok(true));
        for (field, value, explains) in [
            ("severity", json!("advisory"), true),
            ("exit", json!(125), true),
            ("exit", json!(126), false),
            ("status", json!(600), false),
            ("code", json!(""), false),
        ] {
            let mut given = plain.clone();
            given[field] = value;
            assert_eq!(checked(given), Ok(explains), "{field}");
        }
        let mut placed = plain;
        placed["index"] = json!("https://acme.example/errors");
        assert_eq!(checked(placed).unwrap_err().kind, "request");
    }

    #[test]
    fn a_retry_waits_twice_as_long_each_time_until_its_attempts_are_spent() {
        let tried = |given: Value| retry(&given.to_string()).map(|text| answer(&text));
        let default =
            |attempt: u32| json!({ "retry": { "attempts": 3 }, "attempt": attempt, "draw": null });
        assert_eq!(
            tried(default(1)),
            Ok(json!({ "wait_ms": 200, "said": null }))
        );
        assert_eq!(
            tried(default(2)),
            Ok(json!({ "wait_ms": 400, "said": null }))
        );
        assert_eq!(
            tried(default(3)),
            Ok(json!({ "wait_ms": null, "said": "still failing after 3 attempts" }))
        );
        let waits = json!({ "first_ms": 1000, "longest_ms": 1500, "jitter": false });
        let held = json!({ "attempts": 4, "backoff": waits });
        let given = json!({ "retry": held, "attempt": 3, "draw": null });
        assert_eq!(tried(given), Ok(json!({ "wait_ms": 1500, "said": null })));
        let jittered = json!({ "first_ms": 1000, "longest_ms": 60000, "jitter": true });
        let spread = json!({ "attempts": 4, "backoff": jittered });
        let drawn = |draw: u64| tried(json!({ "retry": spread, "attempt": 2, "draw": draw }));
        assert!(drawn(65535).is_ok());
        let refused = drawn(65536).unwrap_err();
        assert_eq!(refused.kind, "out_of_range");
        assert_eq!(retry("{}").unwrap_err().kind, "request");
    }
}
