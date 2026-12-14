//! The shared vectors of `vectors/moth-otel/`, run through this crate.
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
//! - `otlp/…`: `input` is `{ "service", "resource", "spans" }`, the name of
//!   the service, the attributes it says of itself beside it, and the spans
//!   begun and ended in turn, each through a redactor of the rules that
//!   ship. A span is `{ "name", "kind", "trace_id", "span_id", "parent",
//!   "start", "end", "attributes", "status" }`: its kind one of `internal`,
//!   `server`, `client`, `producer` and `consumer`; `trace_id` given for a
//!   span with no parent alone; `parent` none, `{ "traceparent",
//!   "tracestate" }` read from a request, or `{ "span": n }`, the span of
//!   the list at `n`, counted from 0, which began before it; `start` and
//!   `end` nanoseconds since the Unix epoch, as a string of digits;
//!   `attributes` each `{ "key" }` with one of `text`, `int`, `bool` and
//!   `double`; and `status` none, `"ok"` or `{ "error": words }`. `expect`
//!   is `{ "ok": <export> }`, the document a collector is sent, as JSON,
//!   or `{ "ok": null }` where no span is kept to be sent.
//!
//! An error is its kind: `malformed`, `forbidden_version`, `trailing`,
//! `zero_trace_id` and `zero_parent_id` for a `traceparent`, and `member`,
//! `key`, `value`, `repeated` and `too_many` for a `tracestate`.
//!
//! Each case of `traceparent/`, `tracestate/` and `context/` holds to one
//! rule of W3C Trace Context's first level, a Recommendation of 2021, and
//! the examples it gives. A case of `otlp/` holds to OTLP's encoding of
//! traces in JSON, version 1 of its protocol.

#[cfg(test)]
mod runner {
    use http::{HeaderMap, HeaderName, HeaderValue};
    use jiff::Timestamp;
    use lunarlight_moth_otel::{
        Endpoint, Kind, SpanContext, Status, TraceState, Tracing, read_traceparent,
    };
    use lunarlight_redact::Redactor;
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{FakeClock, FakeRandom};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Export {
        service: String,
        #[serde(default)]
        resource: Vec<Attribute>,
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
        Received {
            traceparent: String,
            tracestate: Option<String>,
        },
        Begun {
            span: usize,
        },
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Attribute {
        key: String,
        text: Option<String>,
        int: Option<i64>,
        bool: Option<bool>,
        double: Option<f64>,
    }

    impl Attribute {
        fn value(&self) -> lunarlight_moth_otel::Value {
            match (&self.text, self.int, self.bool, self.double) {
                (Some(text), None, None, None) => text.as_str().into(),
                (None, Some(int), None, None) => int.into(),
                (None, None, Some(value), None) => value.into(),
                (None, None, None, Some(double)) => double.into(),
                _ => panic!("{}: give one of text, int, bool and double", self.key),
            }
        }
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
        [
            Kind::Internal,
            Kind::Server,
            Kind::Client,
            Kind::Producer,
            Kind::Consumer,
        ]
        .into_iter()
        .find(|kind| kind.name() == name)
        .unwrap_or_else(|| panic!("no kind {name}"))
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
        let mut headers = HeaderMap::new();
        for header in input["headers"].as_array().unwrap() {
            let name = HeaderName::from_bytes(header[0].as_str().unwrap().as_bytes()).unwrap();
            let value = HeaderValue::from_str(header[1].as_str().unwrap()).unwrap();
            headers.append(name, value);
        }
        let received = SpanContext::received(&headers);
        json!({ "ok": received.as_ref().map(context) })
    }

    fn exported(input: Json) -> Json {
        let input: Export = serde_json::from_value(input).unwrap();
        let mut drawn = Vec::new();
        for span in &input.spans {
            if span.parent.is_none() {
                drawn.extend(bytes(span.trace_id.as_deref().unwrap()));
            }
            drawn.extend(bytes(&span.span_id));
        }
        let mut tracing = Tracing::new(
            &input.service,
            Endpoint::new("https://collector.example/v1/traces"),
            Redactor::builder().build().unwrap(),
        );
        for attribute in &input.resource {
            tracing = tracing.resource(&attribute.key, attribute.value());
        }
        let clock = FakeClock::default();
        let tracer = tracing.start(clock.clone(), FakeRandom::of(drawn));
        let mut begun: Vec<SpanContext> = Vec::new();
        for span in &input.spans {
            let parent = match &span.parent {
                None => None,
                Some(Parent::Received {
                    traceparent,
                    tracestate,
                }) => {
                    let state = TraceState::read(tracestate.as_deref()).unwrap();
                    Some(read_traceparent(traceparent).unwrap().with_state(state))
                }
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
        let export = tracer.take();
        let sent: Option<Json> =
            export.map(|export| serde_json::from_slice(&export.request().body).unwrap());
        json!({ "ok": sent })
    }

    fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("traceparent") => traceparent(&input),
            Some("tracestate") => tracestate(&input),
            Some("context") => received(&input),
            Some("otlp") => exported(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/moth-otel"),
            "moth-otel",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
