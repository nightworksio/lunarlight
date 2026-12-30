//! The shared vectors of `vectors/promql/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `parse/…`: `input` is `{ "queries": [ … ] }`, and `expect` is
//!   `{ "ok": [ … ] }`, for each query `{ "type" }`, what it is answered
//!   with by Prometheus' word, or `{ "error", "at" }`, the kind and the byte
//!   it is at, with `"name"` where it is an experiment's.
//! - `evaluate/…`: `input` is `{ "steps": [ … ] }`, done in turn. A step is
//!   `{ "load": { "every", "series" } }`, which adds to the store; or a
//!   query, `{ "query", "at" }` about one moment or
//!   `{ "query", "start", "end", "step" }` over a range, in milliseconds.
//!   `"lookback"`, `"subquery_step"`, `"delayed_names"` and `"limits"`, any
//!   of `steps`, `series`, `samples`, `reads` and `work`, set the engine.
//!   `expect` is `{ "ok": [ … ] }`, an answer for each query.
//! - `api/…`: `input` is `{ "load", "now", "path", "query" }`, with `"form"`
//!   and `"metadata"` where there are some, and `expect` is
//!   `{ "ok": { "status", "body" } }`.
//! - `suite/…`: Prometheus' own cases, in the shape of `parse/` or of
//!   `evaluate/`.
//!
//! A series that is loaded has its labels and its `values`, `every` so many
//! milliseconds from 1970 on: a number, `stale` where the series ends, `_`
//! for no sample, `1+2x3` for `1 3 5 7`, `1x3` for four times 1 and `_x3`
//! for three times none.
//!
//! An answer is `{ "scalar" }`, `{ "text" }`, `{ "vector" }`, each series its
//! `labels` and its `value`, or `{ "matrix" }`, each its `labels` and its
//! `samples` as `at:value`; or `{ "error" }`. A vector is in the order of its
//! labels unless it says that it is `"ordered"`. `"warnings"` and `"infos"`
//! are there where there are some. A number is a text, as Go's `%g` writes
//! it, and one that is worked out may be off by what a last digit rounds, or
//! in `suite/` by a millionth, as Prometheus' own suite allows.
//!
//! # Where the cases come from
//!
//! `suite/` is made from Prometheus 3.17, as the notice beside it says. Every
//! other answer was worked out by an engine written apart in Python after
//! Prometheus' source, which answers each case of that suite as it asks.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use lunarlight_clock::Timestamp;
    use lunarlight_exposition::{Family, Format, MetricType, number};
    use lunarlight_promql::{
        Answer, Api, Endpoint, Engine, Labels, Limits, Memory, MemoryLimits, Query, STALE, Value,
    };
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{StoppedClock, answered};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};
    use std::time::Duration;

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Parsing {
        queries: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Evaluating {
        steps: Vec<Step>,
        lookback: Option<u64>,
        subquery_step: Option<u64>,
        #[serde(default)]
        delayed_names: bool,
        #[serde(default)]
        limits: Bounds,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        steps: Option<usize>,
        series: Option<usize>,
        samples: Option<usize>,
        reads: Option<usize>,
        work: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(untagged, deny_unknown_fields)]
    enum Step {
        Load {
            load: Load,
        },
        Instant {
            query: String,
            at: i64,
        },
        Range {
            query: String,
            start: i64,
            end: i64,
            step: i64,
        },
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Load {
        every: i64,
        series: Vec<Loaded>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Loaded {
        labels: BTreeMap<String, String>,
        values: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        load: Load,
        now: i64,
        path: String,
        query: String,
        #[serde(default)]
        form: String,
        #[serde(default)]
        metadata: Vec<Described>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Described {
        metric: String,
        #[serde(rename = "type")]
        kind: String,
        help: String,
        unit: String,
    }

    /// What was loaded: a load may add moments before those of another.
    type Loads = BTreeMap<Labels, BTreeMap<i64, f64>>;

    fn read(value: &str) -> f64 {
        number::read(value).unwrap()
    }

    /// The values a text such as `1+2x3 _ stale` writes.
    fn values(written: &str) -> Vec<Option<f64>> {
        let mut values = Vec::new();
        for word in written.split_whitespace() {
            let (word, times) = match word.split_once('x') {
                Some((word, times)) => (word, times.parse::<usize>().unwrap()),
                None => (word, 0),
            };
            if word == "_" {
                values.extend(std::iter::repeat_n(None, times.max(1)));
                continue;
            }
            if word == "stale" {
                values.push(Some(STALE));
                continue;
            }
            // The sign of a step is one that no exponent has.
            let step = word
                .char_indices()
                .skip(1)
                .find(|(at, sign)| matches!(sign, '+' | '-') && !word[..*at].ends_with(['e', 'E']))
                .map(|(at, _)| at);
            let (first, step) = word.split_at(step.unwrap_or(word.len()));
            let step = if step.is_empty() { 0.0 } else { read(step) };
            let mut value = read(first);
            for _ in 0..=times {
                values.push(Some(value));
                value += step;
            }
        }
        values
    }

    fn load(loads: &mut Loads, load: &Load) {
        for series in &load.series {
            let samples = loads.entry(Labels::new(series.labels.clone())).or_default();
            for (at, value) in (0..)
                .step_by(usize::try_from(load.every).unwrap())
                .zip(values(&series.values))
            {
                samples.extend(value.map(|value| (at, value)));
            }
        }
    }

    fn stored(loads: &Loads) -> Memory {
        let limits = MemoryLimits::new().samples(100_000).label_bytes(100_000);
        let store = Memory::new(limits);
        for (labels, samples) in loads {
            for (at, value) in samples {
                store.record(labels, *at, *value).unwrap();
            }
        }
        store
    }

    fn labels(labels: &Labels) -> Json {
        labels
            .iter()
            .map(|(name, value)| (name.to_owned(), json!(value)))
            .collect::<serde_json::Map<_, _>>()
            .into()
    }

    /// `answer` as a vector has it, a vector's series in the order of their
    /// labels where it is not `ordered`.
    fn shown(answer: Answer, ordered: bool) -> Json {
        let mut shown = match answer.value {
            Value::Scalar(sample) => json!({ "scalar": number::general(sample.value) }),
            Value::Text(_, text) => json!({ "text": text }),
            Value::Vector(mut vector) => {
                if !ordered {
                    vector.sort_by(|one, other| one.0.cmp(&other.0));
                }
                let series: Vec<Json> = vector
                    .iter()
                    .map(|(held, sample)| {
                        json!({ "labels": labels(held), "value": number::general(sample.value) })
                    })
                    .collect();
                json!({ "vector": series })
            }
            Value::Matrix(matrix) => {
                let series: Vec<Json> = matrix
                    .iter()
                    .map(|series| {
                        let samples: Vec<String> = series
                            .samples
                            .iter()
                            .map(|sample| {
                                format!("{}:{}", sample.at, number::general(sample.value))
                            })
                            .collect();
                        json!({ "labels": labels(&series.labels), "samples": samples.join(" ") })
                    })
                    .collect();
                json!({ "matrix": series })
            }
            _ => panic!("no such value"),
        };
        if ordered {
            shown["ordered"] = json!(true);
        }
        for (name, notes) in [("warnings", answer.warnings), ("infos", answer.infos)] {
            if !notes.is_empty() {
                shown[name] = json!(notes);
            }
        }
        shown
    }

    /// Whether two numbers are the same but for the part `within` of their
    /// size.
    fn alike(one: f64, other: f64, within: f64) -> bool {
        one.to_bits() == other.to_bits()
            || (one.is_nan() && other.is_nan())
            || (one.is_infinite() && one.total_cmp(&other).is_eq())
            || (one.is_finite()
                && other.is_finite()
                && (one - other).abs() <= within * (one.abs() + other.abs()))
    }

    /// Whether two texts are the same but for their numbers, which may be
    /// off by `within`.
    fn close(one: &str, other: &str, within: f64) -> bool {
        let words = |text: &str| -> Vec<(String, f64)> {
            text.split(' ')
                .map(|word| {
                    let (at, value) = word.rsplit_once(':').unwrap_or(("", word));
                    let value = number::read(value);
                    // A word that is no number has to be the same whole.
                    let rest = if value.is_some() { at } else { word };
                    (rest.to_owned(), value.unwrap_or(0.0))
                })
                .collect()
        };
        let (one, other) = (words(one), words(other));
        one.len() == other.len()
            && one
                .iter()
                .zip(&other)
                .all(|(one, other)| one.0 == other.0 && alike(one.1, other.1, within))
    }

    /// `answer` with each number that is `within` reach of the one `expect`
    /// has in its place written as that.
    fn drawn(expect: &Json, answer: Json, within: f64) -> Json {
        match (expect, answer) {
            (Json::Object(expect), Json::Object(answer)) => answer
                .into_iter()
                .map(|(name, held)| {
                    let wanted = expect.get(&name).unwrap_or(&Json::Null);
                    let held = match (name.as_str(), wanted, &held) {
                        (
                            "scalar" | "value" | "samples",
                            Json::String(wanted),
                            Json::String(found),
                        ) if close(wanted, found, within) => {
                            json!(wanted)
                        }
                        ("vector" | "matrix", _, _) => drawn(wanted, held, within),
                        _ => held,
                    };
                    (name, held)
                })
                .collect::<serde_json::Map<_, _>>()
                .into(),
            (Json::Array(expect), Json::Array(answer)) => {
                let wanted = expect.iter().chain(std::iter::repeat(&Json::Null));
                let drawn = answer
                    .into_iter()
                    .zip(wanted)
                    .map(|(held, wanted)| drawn(wanted, held, within));
                Json::Array(drawn.collect())
            }
            (_, answer) => answer,
        }
    }

    fn parse_case(input: Json) -> Json {
        let parsing: Parsing = serde_json::from_value(input).unwrap();
        let told = parsing
            .queries
            .iter()
            .map(|query| match Query::parse(query, Limits::new()) {
                Ok(query) => json!({ "type": query.result_type() }),
                Err(error) => {
                    let mut told = json!({ "error": error.kind(), "at": error.at() });
                    if let lunarlight_promql::Kind::Experimental { name } = error.reason() {
                        told["name"] = json!(name);
                    }
                    told
                }
            });
        json!({ "ok": told.collect::<Vec<_>>() })
    }

    fn evaluate_case(input: Json, expect: &Json, within: f64) -> Json {
        let asked: Evaluating = serde_json::from_value(input).unwrap();
        let own = Limits::new();
        let limits = own
            .steps(asked.limits.steps.unwrap_or(own.most_steps()))
            .series(asked.limits.series.unwrap_or(own.most_series()))
            .samples(asked.limits.samples.unwrap_or(own.most_samples()))
            .reads(asked.limits.reads.unwrap_or(own.most_reads()))
            .work(asked.limits.work.unwrap_or(own.most_work()));
        let engine = |loads: &Loads| {
            let clock = StoppedClock::at(Timestamp::UNIX_EPOCH);
            let mut engine = Engine::new(stored(loads), clock)
                .limits(limits)
                .delayed_names(asked.delayed_names);
            if let Some(lookback) = asked.lookback {
                engine = engine.lookback(Duration::from_millis(lookback));
            }
            if let Some(step) = asked.subquery_step {
                engine = engine.subquery_step(Duration::from_millis(step));
            }
            engine
        };
        let mut loads = Loads::new();
        let mut held = engine(&loads);
        let mut answers = Vec::new();
        for step in &asked.steps {
            let ordered = expect["ok"][answers.len()]["ordered"] == json!(true);
            let answer = match step {
                Step::Load { load: more } => {
                    load(&mut loads, more);
                    held = engine(&loads);
                    continue;
                }
                Step::Instant { query, at } => Query::parse(query, limits)
                    .and_then(|query| answered(held.instant(&query, *at)).unwrap()),
                Step::Range {
                    query,
                    start,
                    end,
                    step,
                } => Query::parse(query, limits)
                    .and_then(|query| answered(held.range(&query, *start, *end, *step)).unwrap()),
            };
            answers.push(match answer {
                Ok(answer) => shown(answer, ordered),
                Err(error) => json!({ "error": error.kind() }),
            });
        }
        json!({ "ok": drawn(&expect["ok"], Json::Array(answers), within) })
    }

    fn api_case(input: Json) -> Json {
        let asked: Asked = serde_json::from_value(input).unwrap();
        let mut loads = Loads::new();
        load(&mut loads, &asked.load);
        let store = stored(&loads);
        let described: Vec<Family> = asked
            .metadata
            .iter()
            .map(|known| {
                let kind = MetricType::written(&known.kind, Format::OpenMetrics).unwrap();
                Family::new(&known.metric, kind)
                    .help(&known.help)
                    .unit(&known.unit)
            })
            .collect();
        store.scrape(&Labels::default(), &described, 0).unwrap();
        let now = Timestamp::from_millisecond(asked.now).unwrap();
        let api = Api::new(Engine::new(store, StoppedClock::at(now)));
        let endpoint = Endpoint::at(&asked.path).unwrap();
        let reply = answered(api.answer(&endpoint, &asked.query, asked.form.as_bytes())).unwrap();
        json!({ "ok": { "status": reply.status, "body": reply.body } })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/promql"),
            "promql",
            |vector: Vector| {
                let kind = vector.case.split('/').next();
                let answer = match kind {
                    Some("api") => api_case(vector.input),
                    Some("parse" | "suite") if vector.input.get("queries").is_some() => {
                        parse_case(vector.input)
                    }
                    Some("evaluate") => evaluate_case(vector.input, &vector.expect, 1e-14),
                    Some("suite") => evaluate_case(vector.input, &vector.expect, 1e-6),
                    _ => panic!("{}: no such kind of case", vector.case),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
