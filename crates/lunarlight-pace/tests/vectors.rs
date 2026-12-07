//! The shared vectors of `vectors/pace/`, run through this crate.
//!
//! They hold when a request that failed is sent again and how long it
//! waits first: the waits an answer names in `Retry-After`, in its
//! rate-limit fields and in its body, the doubling wait the sender chooses
//! where it names none, a jittered wait for a given draw, and the deadline
//! no wait is taken past.
//!
//! # The shapes
//!
//! Every wait is in whole milliseconds; no case names or expects a finer
//! one. A `retry` is `{ "times", "wait_ms", "longest_ms" }`, and where a
//! case has none it is the standard one: two more times, a first wait of
//! 1000 and a longest of 60000. `hints` is a list of
//! `{ "path": [<key>, …], "unit": "seconds" | "millis" }`, a wait, or
//! `{ "path": [<key>, …], "rate_limited": <string> }`, a refusal for the
//! rate limit where the string stands at the path, each array on the way
//! looked through; read in their order, and none where absent.
//!
//! An `answer` is what one sending came to: `{ "status", "headers",
//! "body" }`, the headers a list of `[name, value]` pairs, none and no body
//! where absent; or `{ "unanswered": <kind> }`, where nothing answered, the
//! kind one of `refused`, `unconnected`, `broken` and `timed_out`.
//!
//! - `again/…`: `input` is `{ "retry", "hints", "sent", "answer" }`: the
//!   sending numbered `sent`, the first being 0, came to `answer`. `expect`
//!   is `{ "ok": { "wait_ms": <n> | null } }`, how long to wait before it
//!   is sent again, or `null` where it is not.
//! - `jitter/…`: `input` is `{ "wait_ms", "percent", "draw" }`, a wait the
//!   sender chose, the share it is moved by and a draw from 0 to 65535.
//!   `expect` is `{ "ok": { "wait_ms": <n> } }`, the wait moved, or
//!   `{ "error": "out_of_range" }` for a share above 100. The move is
//!   worked out in whole numbers, each division rounded down:
//!   `spread = wait_ms × percent ÷ 100`, and the moved wait is
//!   `wait_ms − spread + 2 × spread × draw ÷ 65536`.
//! - `send/…`: `input` is `{ "retry", "hints", "method", "repeatable",
//!   "deadline_ms", "jitter", "answers" }`: a request, `GET` and not said to
//!   be repeatable where absent, sent until it is not sent again, its
//!   sendings answered with `answers` in turn. `deadline_ms`, where there is
//!   one, is when the run must end, counted from when the first sending
//!   starts, on a clock that only the waits move. `jitter`, where there is
//!   one, is `{ "percent", "draws" }`, each draw taken in turn for a wait
//!   the sender chose, and none for a wait the answer named. A moved wait
//!   is held to the longest. Once the draws run out, a draw cannot be
//!   made, and the wait is not moved. A source of random bytes gives a draw
//!   as two bytes read big-endian. `expect`
//!   is `{ "ok": { "sent", "waits_ms", "answer" } }`: how many times it was
//!   sent, which is every answer of the case, each wait taken in order, and
//!   the answer it came to, `{ "status" }`, or `{ "unanswered", "attempts" }`
//!   with how many times it was sent where the last went unanswered.

#[cfg(test)]
mod directory {
    //! `vectors/pace/`, read when the test runs.

    /// Every vector of `vectors/pace/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/pace");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use std::future::Future;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};
    use std::time::Duration;

    use jiff::{SignedDuration, Timestamp};
    use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response, UnansweredKind};
    use lunarlight_pace::{Hint, Jitter, Retry, Retrying};
    use lunarlight_secret::SecretText;
    use lunarlight_testkit::vectors::answer_every;
    use lunarlight_testkit::{FakeClock, FakeRandom, FakeTimer, ScriptedHttp};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::directory;

    const URL: &str = "https://api.example/notes";

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Json,
        expect: Json,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Settings {
        times: u32,
        wait_ms: u64,
        longest_ms: u64,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Hinted {
        path: Vec<String>,
        unit: Option<String>,
        rate_limited: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answer {
        status: Option<u16>,
        #[serde(default)]
        headers: Vec<(String, String)>,
        body: Option<String>,
        unanswered: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Again {
        retry: Option<Settings>,
        #[serde(default)]
        hints: Vec<Hinted>,
        sent: u32,
        answer: Answer,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Moved {
        wait_ms: u64,
        percent: u8,
        draw: u16,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Draws {
        percent: u8,
        draws: Vec<u16>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Send {
        retry: Option<Settings>,
        #[serde(default)]
        hints: Vec<Hinted>,
        method: Option<String>,
        #[serde(default)]
        repeatable: bool,
        deadline_ms: Option<i64>,
        jitter: Option<Draws>,
        answers: Vec<Answer>,
    }

    fn retry(settings: Option<Settings>) -> Retry {
        settings.map_or(Retry::STANDARD, |settings| Retry {
            times: settings.times,
            wait: Duration::from_millis(settings.wait_ms),
            longest: Duration::from_millis(settings.longest_ms),
        })
    }

    fn hints(hinted: Vec<Hinted>) -> Vec<Hint> {
        hinted
            .into_iter()
            .map(|hint| match (hint.unit.as_deref(), hint.rate_limited) {
                (Some("seconds"), None) => Hint::seconds(hint.path),
                (Some("millis"), None) => Hint::millis(hint.path),
                (None, Some(value)) => Hint::rate_limited(hint.path, value),
                (unit, value) => panic!("no such hint: {unit:?}, {value:?}"),
            })
            .collect()
    }

    fn unanswered(kind: &str) -> UnansweredKind {
        [
            UnansweredKind::Refused,
            UnansweredKind::Unconnected,
            UnansweredKind::Broken,
            UnansweredKind::TimedOut,
        ]
        .into_iter()
        .find(|known| known.name() == kind)
        .unwrap_or_else(|| panic!("no such kind of unanswered: {kind}"))
    }

    /// The answer a vector describes, as a client would hand it back.
    fn answer(answer: Answer) -> Result<Response, UnansweredKind> {
        match (answer.status, answer.unanswered) {
            (Some(status), None) => {
                let headers = answer
                    .headers
                    .iter()
                    .map(|(name, value)| (name.as_str(), value.as_str()));
                let body = answer.body.unwrap_or_default();
                Ok(Response::new(status, Headers::received(headers), body))
            }
            (None, Some(kind)) => Err(unanswered(&kind)),
            _ => panic!("an answer has a status or is unanswered"),
        }
    }

    /// `wait` in whole milliseconds, which every wait of a vector is.
    fn millis(wait: Duration) -> u64 {
        let whole = u64::try_from(wait.as_millis()).unwrap();
        assert_eq!(Duration::from_millis(whole), wait, "a wait finer than 1 ms");
        whole
    }

    fn again(input: Json) -> Json {
        let input: Again = serde_json::from_value(input).unwrap();
        let answer = answer(input.answer)
            .map_err(|kind| HttpError::new(kind, &SecretText::plain(URL), "the vector says so"));
        let wait = retry(input.retry).again(input.sent, &answer, &hints(input.hints));
        json!({ "ok": { "wait_ms": wait.map(millis) } })
    }

    fn jitter(input: Json) -> Json {
        let input: Moved = serde_json::from_value(input).unwrap();
        let Some(jitter) = Jitter::percent(input.percent) else {
            return json!({ "error": "out_of_range" });
        };
        let moved = jitter.spread(Duration::from_millis(input.wait_ms), input.draw);
        json!({ "ok": { "wait_ms": millis(moved) } })
    }

    /// What `work` answers, with every wait in it let pass on fake time.
    fn ran<F: Future>(timer: &FakeTimer, work: F) -> F::Output {
        let mut work = pin!(timer.run(work));
        let mut context = Context::from_waker(Waker::noop());
        for _ in 0..1000 {
            if let Poll::Ready(answer) = work.as_mut().poll(&mut context) {
                return answer;
            }
        }
        panic!("the work never ended")
    }

    fn send(input: Json) -> Json {
        let input: Send = serde_json::from_value(input).unwrap();
        let method = match input.method.as_deref().unwrap_or("GET") {
            "GET" => Method::Get,
            "POST" => Method::Post,
            "PUT" => Method::Put,
            "PATCH" => Method::Patch,
            "DELETE" => Method::Delete,
            method => panic!("no such method: {method}"),
        };
        let http = input
            .answers
            .into_iter()
            .fold(ScriptedHttp::default(), |http, answered| {
                match answer(answered) {
                    Ok(response) => http.answering(method, URL, response),
                    Err(kind) => http.failing(method, URL, kind),
                }
            });
        let start = Timestamp::from_second(1_700_000_000).unwrap();
        let clock = FakeClock::at(start);
        let timer = FakeTimer::new(&clock);
        let mut retrying = Retrying::new(&http, &clock, &timer, retry(input.retry));
        for hint in hints(input.hints) {
            retrying = retrying.hinted(hint);
        }
        if let Some(deadline) = input.deadline_ms {
            let deadline = start
                .checked_add(SignedDuration::from_millis(deadline))
                .unwrap();
            retrying = retrying.until(deadline);
        }
        if let Some(draws) = input.jitter {
            let bytes: Vec<u8> = draws
                .draws
                .iter()
                .flat_map(|draw| draw.to_be_bytes())
                .collect();
            let jitter = Jitter::percent(draws.percent).unwrap();
            retrying = retrying.jittered(jitter, FakeRandom::of(bytes));
        }
        let mut request = Request::new(method, URL.into());
        if input.repeatable {
            request = request.repeatable();
        }
        let answered = match ran(&timer, retrying.send(request)) {
            Ok(response) => json!({ "status": response.status }),
            Err(error) => json!({
                "unanswered": error.unanswered().name(),
                "attempts": error.attempts(),
            }),
        };
        // Every answer the case scripts is the answer to a sending.
        http.finish().unwrap();
        let waits: Vec<u64> = timer.waits().into_iter().map(millis).collect();
        json!({ "ok": {
            "sent": http.sent().len(),
            "waits_ms": waits,
            "answer": answered,
        } })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("again") => again(input),
            Some("jitter") => jitter(input),
            Some("send") => send(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "pace");
            assert_eq!(vector.case, path);
            let answer = answer_case(&vector.case, vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }
}
