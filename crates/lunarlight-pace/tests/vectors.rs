//! The shared vectors of `vectors/pace/`, run through this crate.
//!
//! They hold when a request that failed is sent again and how long it
//! waits first: the waits an answer names in `Retry-After`, in its
//! rate-limit fields and in its body, the doubling wait the sender chooses
//! where it names none, how a jittered wait is taken, and the deadline no
//! wait is taken past, and what an answer is to a circuit breaker. How far
//! a wait is moved for a given draw, and what a breaker does with an
//! outcome, are held by `vectors/backoff/`, where the rules are.
//!
//! # The shapes
//!
//! Every wait is in whole milliseconds; no case names or expects a finer
//! one. A `retry` is `{ "attempts", "wait_ms", "longest_ms", "timed_out",
//! "reset" }`, `attempts` counting every sending, the first included;
//! `timed_out`, `false` where absent, whether a request that timed out is
//! sent again; and `reset`, `true` where absent, whether a refusal for the
//! rate limit is waited for until its rate-limit fields say it resets, or
//! only `Retry-After` and the hints name a wait. Where a case has none it
//! is the standard one: three attempts, a first wait of 1000, a longest of
//! 60000, a timeout not sent again and the reset read. `hints` is a list of
//! `{ "path": [<key>, …], "unit": "seconds" | "millis" }`, a wait, or
//! `{ "path": [<key>, …], "rate_limited": <string> }`, a refusal for the
//! rate limit where the string stands at the path, each array on the way
//! looked through; read in their order, and none where absent.
//!
//! An `answer` is what one sending came to: `{ "status", "headers",
//! "body" }`, the headers a list of `[name, value]` pairs, none and no body
//! where absent; or `{ "unanswered": <kind> }`, where nothing answered, the
//! kind one of `unsendable`, `refused`, `unconnected`, `broken` and
//! `timed_out`.
//!
//! - `again/…`: `input` is `{ "retry", "hints", "sent", "answer" }`: the
//!   sending numbered `sent`, the first being 0, came to `answer`. `expect`
//!   is `{ "ok": { "wait_ms": <n> | null } }`, how long to wait before it
//!   is sent again, or `null` where it is not. It is asked of the answer
//!   as a client hands it back and of what was heard of it, its status and
//!   headers, or how nothing answered, and the two answer alike.
//! - `send/…`: `input` is `{ "retry", "hints", "method", "repeatable",
//!   "deadline_ms", "deadline_read", "jitter", "untimed", "answers" }`: a
//!   request, `GET` and not said to be repeatable where absent, sent until
//!   it is not sent again, its sendings answered with `answers` in turn.
//!   `deadline_ms`, where there is one, is when the run must end, counted
//!   from when the first sending starts, on a clock that only the waits
//!   move. `deadline_read`, where there is one, is a deadline a source the
//!   caller shares answers, read again before each wait: a list of
//!   `{ "from_ms", "deadline_ms" }`, each saying that from `from_ms` on, as
//!   the same clock counts, the source answers `deadline_ms`, or no
//!   deadline where it is `null`; before the first, it answers none. A case
//!   has one or the other or neither. `jitter`, where there is
//!   one, is `{ "percent", "draws" }`, each draw taken in turn for a wait
//!   the sender chose, and none for a wait the answer named. A moved wait
//!   is held to the longest. Once the draws run out, a draw cannot be
//!   made, and the wait is not moved. A source of random bytes gives a draw
//!   as two bytes read big-endian. `untimed`, `false` where absent, is a
//!   sender given no timer, which sends every request once, and is given
//!   no `retry`. `expect`
//!   is `{ "ok": { "sent", "waits_ms", "answer" } }`: how many times it was
//!   sent, which is every answer of the case, each wait taken in order, and
//!   the answer it came to, `{ "status" }`, or `{ "unanswered", "attempts" }`
//!   with how many times it was sent where the last went unanswered.
//! - `outcome/…`: `input` is `{ "hints", "reset", "answer" }`, `reset`,
//!   `true` where absent, whether a refusal for the rate limit names the
//!   wait until its rate-limit fields say it resets, as a `retry`'s does.
//!   `expect` is `{ "ok": { "outcome", "after_ms" } }`: what the answer
//!   is to a breaker, one of `answered`, `failed`, `throttled` and
//!   `untold`, and for `throttled` the wait it names, `null` where it
//!   names none and for every other outcome.
//! - `allowance/…`: `input` is `{ "most", "steps" }`: an allowance of
//!   `most`, and what is done with it in turn, each step one of
//!   `{ "reserve": <estimate> }`, `{ "spend": <amount> }`,
//!   `{ "count": <amount> }`, `{ "settle": <reservation>, "actual": <n> }`,
//!   `{ "release": <reservation> }` and `{ "drop": <reservation> }`, a
//!   reservation named by its place among the reservations made, the first
//!   being 0. A refused reservation is a place too, which no later step
//!   names. `expect` is `{ "ok": [ … ] }`, an answer for each step:
//!   `{ "refused", "spent", "held", "left" }`, `refused` being what was
//!   left where a reservation or a spending was refused for it, and `null`
//!   otherwise, and the three after the step.
//! - `paced/…`: `input` is `{ "every_ms", "burst", "requests", "steps" }`:
//!   a pace of one request each `every_ms` and `burst` at once, one where
//!   absent, with a budget of `requests` requests, none where absent, and
//!   the `GET` requests sent through it in turn, each step `"sent"`, a
//!   request answered once its turn comes, or `"given_up"`, one given up
//!   while it waits for its turn, before it is sent. The clock moves only
//!   by the waits taken, and a wait given up moves it by none. `expect` is
//!   `{ "ok": [ … ] }`, an answer for each step: `{ "wait_ms", "sent" }`,
//!   the wait the request was given for its turn, 0 where it had none and
//!   `null` where it was refused, and how many requests the pace counts as
//!   sent after the step.
//! - `failure/…`: `input` is `{ "failure", "attempt", "most", "backoff",
//!   "longest_ms", "draw" }`: a failure of a piece of work, whose try
//!   numbered `attempt`, the first being 1, failed so, the work being tried
//!   `most` times in all. `failure` is `{ "made", "reason", "after_ms",
//!   "retry", "hints", "answer" }`, `made` naming how it was made, one of
//!   `again`, `after` (with `after_ms`), `never` and `answered` (with an
//!   `answer` and a `retry` and `hints` as above). `backoff` is `{
//!   "first_ms", "longest_ms", "jitter" }`, `jitter` `false` where absent,
//!   and where the case has none, a first wait of 1000 and a longest of
//!   60000, unjittered. `draw`, where there is one, moves a jittered wait.
//!   `expect` is `{ "ok": { "kind", "passes", "named_ms", "decided" } }`:
//!   the failure's kind, whether trying again may do it, the wait it names
//!   or `null`, and `{ "wait_ms" }`, how long the work waits before its
//!   next try, or `{ "given_up": { "kind", "said" } }`, why it is tried no
//!   more, in words.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::{SignedDuration, Timestamp};
    use lunarlight_clock::Clock;
    use lunarlight_http::{Headers, Http, HttpError, Method, Request, Response, UnansweredKind};
    use lunarlight_pace::{
        Allowance, Backoff, Budget, Currency, Heard, Hint, Jitter, Outcome, Pace, Rate, Reserved,
        Retry, Retrying, Tries, WorkError, outcome,
    };
    use lunarlight_port::poll_once;
    use lunarlight_secret::SecretText;
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{FakeRandom, ScriptedHttp, StoppedClock, StoppedTimer};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    const URL: &str = "https://api.example/notes";

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Settings {
        attempts: u32,
        wait_ms: u64,
        longest_ms: u64,
        #[serde(default)]
        timed_out: bool,
        reset: Option<bool>,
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
        deadline_read: Option<Vec<Read>>,
        jitter: Option<Draws>,
        #[serde(default)]
        untimed: bool,
        answers: Vec<Answer>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Read {
        from_ms: i64,
        deadline_ms: Option<i64>,
    }

    fn retry(settings: Option<Settings>) -> Retry {
        settings.map_or(Retry::STANDARD, |settings| Retry {
            attempts: settings.attempts,
            wait: Duration::from_millis(settings.wait_ms),
            longest: Duration::from_millis(settings.longest_ms),
            timed_out: settings.timed_out,
            reset: settings.reset.unwrap_or(true),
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
        UnansweredKind::named(kind).unwrap_or_else(|| panic!("no such kind of unanswered: {kind}"))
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

    /// The wait, asked of the answer and of what was heard of it, which
    /// are one decision and answer alike.
    fn again(input: Json) -> Json {
        let input: Again = serde_json::from_value(input).unwrap();
        let (retry, hints) = (retry(input.retry), hints(input.hints));
        let answer = answer(input.answer);
        let heard = match &answer {
            Ok(response) => Heard::Answered {
                status: response.status,
                headers: &response.headers,
                body: response.body.as_deref(),
            },
            Err(kind) => Heard::Unanswered(*kind),
        };
        let heard = retry.again_heard(input.sent, heard, &hints);
        let answer = answer
            .map_err(|kind| HttpError::new(kind, &SecretText::plain(URL), "the vector says so"));
        let wait = retry.again(input.sent, &answer, &hints);
        assert_eq!(heard, wait, "what was heard is decided otherwise");
        json!({ "ok": { "wait_ms": wait.map(millis) } })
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
        let clock = StoppedClock::at(start);
        let timer = StoppedTimer::new(&clock);
        let mut retrying = match (input.untimed, input.retry) {
            (false, settings) => Retrying::new(&http, &clock, &timer, retry(settings)),
            (true, None) => Retrying::once(&http),
            (true, Some(_)) => panic!("a sender with no timer is given no retry"),
        };
        for hint in hints(input.hints) {
            retrying = retrying.hinted(hint);
        }
        let after = move |millis| {
            start
                .checked_add(SignedDuration::from_millis(millis))
                .unwrap()
        };
        match (input.deadline_ms, input.deadline_read) {
            (Some(deadline), None) => retrying = retrying.until(after(deadline)),
            (None, Some(read)) => {
                let now = clock.clone();
                retrying = retrying.until_read(move || {
                    let passed = now.now().duration_since(start).as_millis();
                    read.iter()
                        .rev()
                        .find(|step| i128::from(step.from_ms) <= passed)
                        .and_then(|step| step.deadline_ms.map(after))
                });
            }
            (None, None) => {}
            (Some(_), Some(_)) => panic!("a case has one deadline or the other"),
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
        let answered = match timer.ran(retrying.send(request)).unwrap() {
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

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Counted {
        #[serde(default)]
        hints: Vec<Hinted>,
        reset: Option<bool>,
        answer: Answer,
    }

    fn counted(input: Json) -> Json {
        let input: Counted = serde_json::from_value(input).unwrap();
        let answer = answer(input.answer)
            .map_err(|kind| HttpError::new(kind, &SecretText::plain(URL), "the vector says so"));
        let counted = outcome(&answer, &hints(input.hints), input.reset.unwrap_or(true));
        let after = match counted {
            Outcome::Throttled(after) => after.map(millis),
            _ => None,
        };
        json!({ "ok": { "outcome": counted.name(), "after_ms": after } })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Allowed {
        most: u64,
        steps: Vec<Step>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Step {
        reserve: Option<u64>,
        spend: Option<u64>,
        count: Option<u64>,
        settle: Option<usize>,
        actual: Option<u64>,
        release: Option<usize>,
        drop: Option<usize>,
    }

    /// The reservation made at `place`, which no step has ended.
    fn taken<'a>(reserved: &mut [Option<Reserved<'a>>], place: usize) -> Reserved<'a> {
        reserved
            .get_mut(place)
            .and_then(Option::take)
            .expect("the step names a reservation that is out")
    }

    fn allowed(input: Json) -> Json {
        let input: Allowed = serde_json::from_value(input).unwrap();
        let allowance = Allowance::new(Currency::TOKENS, input.most);
        let mut reserved: Vec<Option<Reserved<'_>>> = Vec::new();
        let mut answers = Vec::new();
        for step in input.steps {
            let refused = match step {
                Step {
                    reserve: Some(estimate),
                    ..
                } => match allowance.reserve(estimate) {
                    Ok(made) => {
                        reserved.push(Some(made));
                        None
                    }
                    Err(overdrawn) => {
                        reserved.push(None);
                        Some(overdrawn.left())
                    }
                },
                Step {
                    spend: Some(amount),
                    ..
                } => allowance.spend(amount).err().map(|o| o.left()),
                Step {
                    count: Some(amount),
                    ..
                } => {
                    allowance.count(amount);
                    None
                }
                Step {
                    settle: Some(place),
                    actual: Some(actual),
                    ..
                } => {
                    taken(&mut reserved, place).settle(actual);
                    None
                }
                Step {
                    release: Some(place),
                    ..
                } => {
                    taken(&mut reserved, place).release();
                    None
                }
                Step {
                    drop: Some(place), ..
                } => {
                    drop(taken(&mut reserved, place));
                    None
                }
                _ => panic!("a step does one thing"),
            };
            answers.push(json!({
                "refused": refused,
                "spent": allowance.spent(),
                "held": allowance.held(),
                "left": allowance.left(),
            }));
        }
        json!({ "ok": answers })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Paced {
        every_ms: u64,
        burst: Option<u32>,
        requests: Option<u64>,
        steps: Vec<String>,
    }

    /// The requests of the case in turn, through one pace: each sent and
    /// answered, or given up while it waits for its turn, polled until it
    /// waits and then let go of.
    fn paced(input: Json) -> Json {
        let input: Paced = serde_json::from_value(input).unwrap();
        let every = Duration::from_millis(input.every_ms);
        let rate = Rate::every(every).burst(input.burst.unwrap_or(1));
        let budget = input
            .requests
            .map_or(Budget::UNLIMITED, |most| Budget::UNLIMITED.requests(most));
        // An answer for each request the client is sent: each step that
        // sends, up to the budget's count. A request given up is never sent
        // and gives its count back, and one past the budget is refused
        // unsent, so the client being sent exactly these says both.
        let sending = input.steps.iter().filter(|step| *step == "sent").count();
        let reaching = input.requests.map_or(sending, |most| {
            sending.min(usize::try_from(most).unwrap_or(usize::MAX))
        });
        let http = (0..reaching).fold(ScriptedHttp::default(), |http, _| {
            http.answering(Method::Get, URL, Response::new(200, Headers::new(), ""))
        });
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let pace = Pace::new(&http, &clock, &timer, rate, budget);
        let get = || Request::new(Method::Get, URL.into());
        let mut answers = Vec::new();
        for step in &input.steps {
            let waited = timer.waits().len();
            let refused = match step.as_str() {
                "sent" => timer.ran(pace.send(get())).unwrap().is_err(),
                "given_up" => {
                    let given_up = poll_once(pace.send(get())).is_pending();
                    assert!(given_up, "a request given up waits for its turn");
                    false
                }
                step => panic!("no such step: {step}"),
            };
            let wait = timer.waits().get(waited).copied().map_or(0, millis);
            answers.push(json!({ "wait_ms": (!refused).then_some(wait), "sent": pace.sent() }));
        }
        http.finish().unwrap();
        json!({ "ok": answers })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Failed {
        failure: Made,
        attempt: u32,
        most: u32,
        backoff: Option<Waits>,
        longest_ms: u64,
        draw: Option<u16>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Made {
        #[serde(rename = "made")]
        how: String,
        reason: String,
        after_ms: Option<u64>,
        retry: Option<Settings>,
        #[serde(default)]
        hints: Vec<Hinted>,
        answer: Option<Answer>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Waits {
        first_ms: u64,
        longest_ms: u64,
        #[serde(default)]
        jitter: bool,
    }

    /// The failure a case makes, as it says it was made.
    fn made(made: Made) -> WorkError {
        let reason = made.reason;
        match (made.how.as_str(), made.after_ms, made.answer) {
            ("again", None, None) => WorkError::again(reason),
            ("after", Some(after), None) => WorkError::after(reason, Duration::from_millis(after)),
            ("never", None, None) => WorkError::never(reason),
            ("answered", None, Some(answered)) => {
                let answered = answer(answered).map_err(|kind| {
                    HttpError::new(kind, &SecretText::plain(URL), "the vector says so")
                });
                WorkError::answered(reason, &answered, &retry(made.retry), &hints(made.hints))
            }
            (made, ..) => panic!("no such failure: {made}"),
        }
    }

    fn failed(input: Json) -> Json {
        let input: Failed = serde_json::from_value(input).unwrap();
        let backoff = input.backoff.map_or(
            Backoff::new(Duration::from_secs(1), Duration::from_mins(1)),
            |waits| Backoff {
                first: Duration::from_millis(waits.first_ms),
                longest: Duration::from_millis(waits.longest_ms),
                jitter: waits.jitter,
            },
        );
        let failure = made(input.failure);
        let tries = Tries::new(input.most, backoff, Duration::from_millis(input.longest_ms));
        let decided = match tries.decide(input.attempt, &failure, input.draw) {
            Ok(wait) => json!({ "wait_ms": millis(wait) }),
            Err(given_up) => json!({ "given_up": {
                "kind": given_up.kind().name(),
                "said": given_up.to_string(),
            } }),
        };
        json!({ "ok": {
            "kind": failure.kind(),
            "passes": failure.passes(),
            "named_ms": failure.named().map(millis),
            "decided": decided,
        } })
    }

    fn answer_case(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("failure") => failed(input),
            Some("allowance") => allowed(input),
            Some("paced") => paced(input),
            Some("again") => again(input),
            Some("send") => send(input),
            Some("outcome") => counted(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/pace"),
            "pace",
            |vector: Vector| {
                let answer = answer_case(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
