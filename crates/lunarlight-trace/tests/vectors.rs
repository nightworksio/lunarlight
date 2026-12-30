//! The shared vectors of `vectors/trace/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `traceparent/…`: `input` is `{ "traceparent" }`, one header's value.
//!   `expect` is `{ "ok": { "trace_id", "parent_id", "sampled", "written" } }`:
//!   the trace's id and its parent's in hexadecimal digits in lower case,
//!   whether its flags say it is sampled, and the `traceparent` a child of
//!   the same span carries on, of version `00`, of which W3C Trace Context's
//!   first level knows the flag that says it is sampled alone.
//! - `tracestate/…`: `input` is `{ "tracestate" }`, the values of each
//!   header of the name, in order. `expect` is `{ "ok": { "members",
//!   "written" } }`: each member as `[key, value]`, in order, and the
//!   `tracestate` they are carried on as.
//! - `context/…`: `input` is `{ "headers" }`, each a request's header as
//!   `[name, value]`, in order. `expect` is `{ "ok": null }` where the
//!   request carries no trace on, and otherwise `{ "ok": { "trace_id",
//!   "parent_id", "sampled", "tracestate" } }`, the last the members kept as
//!   `[key, value]`.
//! - `traces/json/…` and `traces/protobuf/…`: `input` is `{ "service",
//!   "resource", "bytes", "spans" }`, the name of the service, the
//!   attributes it says of itself beside it, the most bytes of spans it
//!   holds, where that is not the default, and the spans begun and ended in
//!   turn. `expect` is `{ "ok": null }` where none was held. A span
//!   is `{ "name", "kind", "trace_id", "span_id", "parent", "start", "end",
//!   "attributes", "status" }`: its kind one of `internal`, `server`,
//!   `client`, `producer` and `consumer`; `trace_id` given for a span with
//!   no parent alone; `parent` none, `{ "traceparent", "tracestate" }` read
//!   from a request, or `{ "span": n }`, the span of the list at `n`,
//!   counted from 0, which began before it; `start` and `end` nanoseconds
//!   since the Unix epoch, as a string of digits; `attributes` each
//!   `{ "key" }` with one of `text`, `int`, `bool` and `double`, or of
//!   `texts`, `ints`, `bools` and `doubles`, a list of one of them; and
//!   `status` none, `"ok"` or `{ "error": words }`.
//! - `metrics/json/…`, `metrics/protobuf/…` and `metrics/prometheus/…`:
//!   `input` is `{ "service", "temporality", "start", "series",
//!   "instruments", "steps" }`: the meter's temporality, `cumulative` or
//!   `delta`; the instant it starts at, as a string of digits of
//!   nanoseconds; the most sets of attributes a metric keeps, where it is
//!   not the default; each instrument as `{ "kind", "name",
//!   "description", "unit", "bounds" }`, its kind `counter` or
//!   `histogram`; and each step as `{ "time", "record" }`, each record
//!   `{ "instrument", "value", "attributes" }`, after which the meter is
//!   read at the step's time. `expect` is `{ "ok": [...] }`, what each
//!   step reads.
//! - `logs/json/…` and `logs/protobuf/…`: `input` is `{ "service",
//!   "records" }`, each record `{ "time", "severity", "body",
//!   "attributes", "context" }`: its severity one of `trace`, `debug`,
//!   `info`, `warn`, `error` and `fatal`, and its context none or
//!   `{ "traceparent", "tracestate" }`, the span it was written in.
//! - `answers/json/…`: `input` is `{ "signal", "records", "body" }`: of
//!   `signal`, `traces`, `metrics` or `logs`, `records` records are made
//!   and taken in one export, spans of no parent, points of a counter
//!   each of its own attributes, or records at `info`, and the collector
//!   answers it `200` in JSON with `body`, a text. `expect` is
//!   `{ "ok": n }`, how many of them the collector took: all of them but
//!   those its `partialSuccess` says it did not, a count read as
//!   `serde_json` reads it, an integer or one in a string within 64 bits,
//!   and none where it says nothing that is read so.
//! - `endpoint/…`: `input` is `{ "encoding", "signal", "url", "url_bound",
//!   "key_bound" }`: a collector at `url`, sent `signal` over `grpc` and
//!   `null` otherwise, each request to it carrying a key as its
//!   `authorization` header. `url_bound` and `key_bound` are what each is
//!   bound to, `{ "name", "hosts", "plain" }`, the last whether it may go
//!   over plain `http`, or `null` for nothing. `expect` is `{ "ok": {
//!   "host" } }`, the host it names, or `{ "error": "misdirected" }` where
//!   either is bound to other hosts.
//!
//! Every text and every attribute passes through a redactor of the rules
//! that ship, of which the cases ask one alone: an attribute whose key is
//! `password` or `token` is told as `[REDACTED]`, whatever it held.
//!
//! An export is what a collector is sent: as JSON under `json/`, as its
//! bytes in hexadecimal digits in lower case under `protobuf/`, and as
//! Prometheus' text under `prometheus/`; `null` where nothing is sent.
//! An error is its kind: `malformed`, `forbidden_version`, `trailing`,
//! `zero_trace_id` and `zero_parent_id` for a `traceparent`, and `member`,
//! `key`, `value`, `repeated` and `too_many` for a `tracestate`.
//!
//! Each case of `traceparent/`, `tracestate/` and `context/` holds to one
//! rule of W3C Trace Context's first level, a Recommendation of 2021, and
//! the examples it gives. A case of `traces/`, `metrics/` and `logs/` holds
//! to OTLP's encodings, in JSON and in the protobuf of
//! `opentelemetry-proto` 1.12.0, and one of `metrics/prometheus/` to
//! Prometheus' text exposition format 0.0.4, and one of `answers/` to
//! OTLP's partial success, of which proto3's JSON writes a count of 64
//! bits as an integer or as one in a string.

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use lunarlight_http::trace_context::{TraceState, read_traceparent};
    use lunarlight_http::{Headers, Response};
    use lunarlight_secret::{Bound, Secret, SecretText};
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{FakeRandom, FakeScrub, StoppedClock};
    use lunarlight_trace::{
        Endpoint, Export, JSON, Kind, Limits, Logging, Metering, Severity, Signal, SpanContext,
        Status, Temporality, Tracing, Value,
    };
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Traces {
        service: String,
        #[serde(default)]
        resource: Vec<Attribute>,
        bytes: Option<usize>,
        spans: Vec<Told>,
    }

    /// A span as a case tells it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Told {
        name: String,
        kind: String,
        trace_id: Option<String>,
        span_id: String,
        parent: Option<Parent>,
        start: String,
        end: String,
        #[serde(default)]
        attributes: Vec<Attribute>,
        status: Option<Json>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields, untagged)]
    enum Parent {
        Received(Received),
        Begun { span: usize },
    }

    /// The context of a span read from a request's headers.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Received {
        traceparent: String,
        tracestate: Option<String>,
    }

    impl Received {
        fn context(&self) -> SpanContext {
            let state = TraceState::read(self.tracestate.as_deref()).unwrap();
            read_traceparent(&self.traceparent)
                .unwrap()
                .with_state(state)
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Attribute {
        key: String,
        text: Option<String>,
        int: Option<i64>,
        bool: Option<bool>,
        double: Option<f64>,
        texts: Option<Vec<String>>,
        ints: Option<Vec<i64>>,
        bools: Option<Vec<bool>>,
        doubles: Option<Vec<f64>>,
    }

    impl Attribute {
        fn value(&self) -> Value {
            let given: Vec<Value> = [
                self.text.as_deref().map(Value::from),
                self.int.map(Value::from),
                self.bool.map(Value::from),
                self.double.map(Value::from),
                self.texts.clone().map(Value::from),
                self.ints.clone().map(Value::from),
                self.bools.clone().map(Value::from),
                self.doubles.clone().map(Value::from),
            ]
            .into_iter()
            .flatten()
            .collect();
            assert_eq!(given.len(), 1, "{}: give one value", self.key);
            given.into_iter().next().unwrap()
        }
    }

    /// `attributes` as an instrument and a logger are told them.
    fn told(attributes: &[Attribute]) -> Vec<(String, Value)> {
        attributes
            .iter()
            .map(|attribute| (attribute.key.clone(), attribute.value()))
            .collect()
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Metrics {
        service: String,
        temporality: String,
        start: String,
        series: Option<usize>,
        instruments: Vec<Instrument>,
        steps: Vec<Step>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Instrument {
        kind: String,
        name: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        unit: String,
        bounds: Option<Vec<f64>>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Step {
        time: String,
        record: Vec<Recorded>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Recorded {
        instrument: String,
        value: f64,
        #[serde(default)]
        attributes: Vec<Attribute>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Logs {
        service: String,
        records: Vec<Record>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Record {
        time: String,
        severity: String,
        body: String,
        #[serde(default)]
        attributes: Vec<Attribute>,
        context: Option<Received>,
    }

    /// The bytes `hex` writes.
    fn bytes(hex: &str) -> Vec<u8> {
        lunarlight_testkit::vectors::unhex(hex).unwrap()
    }

    /// The instant `nanos`, its digits, are after the Unix epoch.
    fn instant(nanos: &str) -> Timestamp {
        Timestamp::from_nanosecond(nanos.parse().unwrap()).unwrap()
    }

    fn kind(name: &str) -> Kind {
        Kind::ALL
            .into_iter()
            .find(|kind| kind.name() == name)
            .unwrap_or_else(|| panic!("no kind {name}"))
    }

    /// The endpoint of the encoding a case's directory names.
    fn endpoint(case: &str) -> Endpoint {
        const COLLECTOR: &str = "https://collector.example/v1/";
        if case.contains("/protobuf/") {
            Endpoint::protobuf(COLLECTOR)
        } else {
            Endpoint::json(COLLECTOR)
        }
    }

    /// What `body`, written in the encoding of `case`, is as a vector
    /// writes it.
    fn written(case: &str, body: &[u8]) -> Json {
        if case.contains("/protobuf/") {
            json!(lunarlight_testkit::vectors::hex(body))
        } else {
            serde_json::from_slice(body).unwrap()
        }
    }

    /// A context as the vectors write one.
    fn context(context: &SpanContext) -> Json {
        let members: Vec<[&str; 2]> = context
            .state()
            .members()
            .map(|(key, value)| [key, value])
            .collect();
        json!({
            "trace_id": context.trace_id().to_string(),
            "parent_id": context.span_id().to_string(),
            "sampled": context.is_sampled(),
            "tracestate": members,
        })
    }

    fn traceparent(input: &Json) -> Json {
        match read_traceparent(input["traceparent"].as_str().unwrap()) {
            Ok(read) => json!({ "ok": {
                "trace_id": read.trace_id().to_string(),
                "parent_id": read.span_id().to_string(),
                "sampled": read.is_sampled(),
                "written": read.traceparent(),
            } }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    fn tracestate(input: &Json) -> Json {
        let values: Vec<&str> = input["tracestate"]
            .as_array()
            .unwrap()
            .iter()
            .map(|value| value.as_str().unwrap())
            .collect();
        match TraceState::read(values) {
            Ok(state) => {
                let members: Vec<[&str; 2]> =
                    state.members().map(|(key, value)| [key, value]).collect();
                json!({ "ok": { "members": members, "written": state.to_string() } })
            }
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    fn received(input: &Json) -> Json {
        let headers: Vec<(&str, &str)> = input["headers"]
            .as_array()
            .unwrap()
            .iter()
            .map(|header| (header[0].as_str().unwrap(), header[1].as_str().unwrap()))
            .collect();
        let received = SpanContext::received(headers);
        json!({ "ok": received.as_ref().map(context) })
    }

    fn traces(case: &str, input: Json) -> Json {
        let input: Traces = serde_json::from_value(input).unwrap();
        let mut drawn = Vec::new();
        for span in &input.spans {
            if span.parent.is_none() {
                drawn.extend(bytes(span.trace_id.as_deref().unwrap()));
            }
            drawn.extend(bytes(&span.span_id));
        }
        let mut tracing = Tracing::new(&input.service, endpoint(case), FakeScrub::shipped());
        for attribute in &input.resource {
            tracing = tracing.resource(&attribute.key, attribute.value());
        }
        if let Some(bytes) = input.bytes {
            tracing = tracing.limits(Limits::new().bytes(bytes));
        }
        let clock = StoppedClock::default();
        let tracer = tracing.start(clock.clone(), FakeRandom::of(drawn));
        let mut begun: Vec<SpanContext> = Vec::new();
        for span in &input.spans {
            let parent = match &span.parent {
                None => None,
                Some(Parent::Received(received)) => Some(received.context()),
                Some(Parent::Begun { span }) => Some(begun[*span].clone()),
            };
            clock.set(instant(&span.start));
            let mut made = tracer
                .begin(&span.name, kind(&span.kind), parent.as_ref())
                .unwrap();
            for attribute in &span.attributes {
                made.set(attribute.key.as_str(), attribute.value());
            }
            match &span.status {
                None => {}
                Some(Json::String(ok)) if ok == "ok" => made.status(Status::Ok),
                Some(status) => {
                    made.status(Status::Error(status["error"].as_str().unwrap().to_owned()));
                }
            }
            begun.push(made.context().clone());
            clock.set(instant(&span.end));
            made.end();
        }
        let sent = tracer
            .take()
            .map(|export| written(case, &export.request().body));
        json!({ "ok": sent })
    }

    fn metrics(case: &str, input: Json) -> Json {
        let input: Metrics = serde_json::from_value(input).unwrap();
        let temporality = Temporality::ALL
            .into_iter()
            .find(|temporality| temporality.name() == input.temporality)
            .unwrap();
        let mut limits = Limits::new();
        if let Some(series) = input.series {
            limits = limits.series(series);
        }
        let clock = StoppedClock::at(instant(&input.start));
        let meter = Metering::new(&input.service, FakeScrub::shipped(), temporality)
            .limits(limits)
            .start(clock.clone());
        for instrument in &input.instruments {
            let Instrument {
                kind,
                name,
                description,
                unit,
                bounds,
            } = instrument;
            match kind.as_str() {
                "counter" => drop(meter.counter(name, description, unit)),
                "histogram" => {
                    let bounds = bounds
                        .clone()
                        .unwrap_or_else(|| lunarlight_trace::DEFAULT_BOUNDS.to_vec());
                    drop(meter.histogram(name, description, unit, &bounds));
                }
                other => panic!("no instrument of the kind {other}"),
            }
        }
        let endpoint = endpoint(case);
        let mut read = Vec::new();
        for step in &input.steps {
            for recorded in &step.record {
                let instrument = input
                    .instruments
                    .iter()
                    .find(|instrument| instrument.name == recorded.instrument)
                    .unwrap();
                let attributes = told(&recorded.attributes);
                if instrument.kind == "counter" {
                    let value = format!("{}", recorded.value).parse::<u64>().unwrap();
                    meter
                        .counter(&instrument.name, "", "")
                        .add(value, attributes);
                } else {
                    meter
                        .histogram(&instrument.name, "", "", &[])
                        .record(recorded.value, attributes);
                }
            }
            clock.set(instant(&step.time));
            if case.contains("/prometheus/") {
                read.push(json!(meter.prometheus()));
            } else {
                let sent = meter
                    .take(&endpoint)
                    .map(|export| written(case, &export.request().body));
                read.push(json!(sent));
            }
        }
        json!({ "ok": read })
    }

    fn logs(case: &str, input: Json) -> Json {
        let input: Logs = serde_json::from_value(input).unwrap();
        let clock = StoppedClock::default();
        let logger =
            Logging::new(&input.service, endpoint(case), FakeScrub::shipped()).start(clock.clone());
        for record in &input.records {
            let severity = Severity::ALL
                .into_iter()
                .find(|severity| severity.name() == record.severity)
                .unwrap();
            clock.set(instant(&record.time));
            let context = record.context.as_ref().map(Received::context);
            logger.emit(
                severity,
                &record.body,
                told(&record.attributes),
                context.as_ref(),
            );
        }
        let sent = logger
            .take()
            .map(|export| written(case, &export.request().body));
        json!({ "ok": sent })
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answered {
        signal: String,
        records: usize,
        body: String,
    }

    /// How many of `records` records of `signal`, taken in one export, the
    /// collector took of those it answered `body` of.
    fn answers(input: Json) -> Json {
        let input: Answered = serde_json::from_value(input).unwrap();
        let endpoint = Endpoint::json("https://collector.example/v1/");
        let clock = StoppedClock::default();
        let answer = Ok(Response::new(
            200,
            Headers::received([("content-type", JSON)]),
            input.body.as_str(),
        ));
        let sent = |export: Option<Export>| export.unwrap().records();
        let taken = match input.signal.as_str() {
            "traces" => {
                let tracer = Tracing::new("answered", endpoint, FakeScrub::shipped())
                    .start(clock, FakeRandom::of(vec![1; 24 * input.records]));
                for _ in 0..input.records {
                    tracer.begin("sent", Kind::Internal, None).unwrap().end();
                }
                tracer.settle(sent(tracer.take()), &answer)
            }
            "metrics" => {
                let meter =
                    Metering::new("answered", FakeScrub::shipped(), Temporality::Cumulative)
                        .start(clock);
                let counter = meter.counter("sent", "", "");
                for record in 0..input.records {
                    counter.add(1, [("record", i64::try_from(record).unwrap())]);
                }
                meter.settle(sent(meter.take(&endpoint)), &answer)
            }
            "logs" => {
                let logger = Logging::new("answered", endpoint, FakeScrub::shipped()).start(clock);
                for _ in 0..input.records {
                    logger.emit(Severity::Info, "sent", Vec::<(&str, Value)>::new(), None);
                }
                logger.settle(sent(logger.take()), &answer)
            }
            other => panic!("no signal {other}"),
        };
        json!({ "ok": taken.unwrap() })
    }

    /// What a collector's address or its key is bound to.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Binding {
        name: String,
        hosts: Vec<String>,
        plain: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Collector {
        encoding: String,
        signal: Option<String>,
        url: String,
        url_bound: Option<Binding>,
        key_bound: Option<Binding>,
    }

    /// `value`, a secret bound as `bound` says.
    fn held(value: &str, bound: Option<Binding>) -> Secret<String> {
        let Some(Binding { name, hosts, plain }) = bound else {
            return Secret::new(value);
        };
        let hosts = Bound::new(hosts).unwrap();
        let bound = if plain { hosts.over_plain() } else { hosts };
        Secret::named(name, value).bound_to(bound)
    }

    /// The host of a collector, or that a secret of it is bound elsewhere.
    fn collector(input: Json) -> Json {
        let input: Collector = serde_json::from_value(input).unwrap();
        let url = SecretText::secret(held(&input.url, input.url_bound));
        let endpoint = match (input.encoding.as_str(), input.signal) {
            ("json", None) => Endpoint::json(url),
            ("protobuf", None) => Endpoint::protobuf(url),
            ("grpc", Some(signal)) => {
                let signal = Signal::ALL.into_iter().find(|one| one.name() == signal);
                Endpoint::grpc(url, signal.unwrap())
            }
            (other, _) => panic!("no encoding {other} of that signal"),
        };
        let endpoint = endpoint.header("authorization", held("Bearer tok-4f9a", input.key_bound));
        match endpoint.misdirected() {
            Some(_) => json!({ "error": "misdirected" }),
            None => json!({ "ok": { "host": endpoint.host() } }),
        }
    }

    /// What this crate answers `input` of `case` with.
    pub(crate) fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("traceparent") => traceparent(&input),
            Some("tracestate") => tracestate(&input),
            Some("context") => received(&input),
            Some("traces") => traces(case, input),
            Some("metrics") => metrics(case, input),
            Some("logs") => logs(case, input),
            Some("answers") => answers(input),
            Some("endpoint") => collector(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/trace"),
            "trace",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
