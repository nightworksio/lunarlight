//! The shared vectors of `vectors/moth-workers/`, run through this crate's
//! plain code, natively.
//!
//! # The shape of a vector
//!
//! - `analytics/…`: `input` is one metric, `{ "name", "temporality" }` and
//!   either `"sum"` or `"histogram"`, its points: `temporality` is `delta`
//!   or `cumulative`; a sum's point is `{ "attributes", "value" }`, and a
//!   histogram's `{ "attributes", "bounds", "count", "sum", "buckets" }`,
//!   its buckets one more than its bounds. `attributes` is a list of `[key,
//!   value]`, each value a text, `true` or `false`, a whole number, or a
//!   number with a fraction, which is a double; a sum's `value` is a whole
//!   number or a double alike. Nothing is redacted or cut. `expect` is `{
//!   "ok": [point] }`, a data point for each point, in order, as
//!   Analytics Engine's `writeDataPoint` takes it: `{ "indexes", "blobs",
//!   "doubles" }`, each number of `doubles` written as ECMAScript writes
//!   it, so a whole one has no fraction.
//!
//! The one index is the metric's name, of at most 96 bytes. The blobs are
//! the attributes, sorted by their keys, each `key=value`: a text as it
//! is, a whole number in decimal, `true` or `false`, and a double as
//! ECMAScript writes it; at most 20, of at most 16 KiB in all. The doubles
//! are a sum's value, or a histogram's count, its sum and its buckets in
//! the order of its bounds; at most 20. An error is the kind of the metric
//! no data point holds, which none of its points is written: `cumulative`,
//! `index_too_long`, `too_many_blobs`, `blobs_too_long`,
//! `too_many_doubles`, or `key`, an attribute's key that holds `=`.

#[cfg(test)]
mod runner {
    use std::borrow::Cow;

    use lunarlight_moth_workers::analytics::{DataPoint, data_points};
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_trace::{
        Counted, Data, HistogramPoint, Limits, Metric, Number, NumberPoint, Scrub, Temporality,
        Value,
    };
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// A scrub that keeps every text as it is, so that a case's attributes
    /// are written as the case says.
    struct Kept;

    impl Scrub for Kept {
        fn text<'t>(&self, text: &'t str) -> Cow<'t, str> {
            Cow::Borrowed(text)
        }

        fn value(&self, _: &mut Json) {}
    }

    /// A point of a sum, as a case writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Summed {
        attributes: Vec<(String, Json)>,
        value: Json,
    }

    /// A point of a histogram, as a case writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bucketed {
        attributes: Vec<(String, Json)>,
        bounds: Vec<f64>,
        count: u64,
        sum: f64,
        buckets: Vec<u64>,
    }

    /// A metric, as a case writes it.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        name: String,
        temporality: String,
        sum: Option<Vec<Summed>>,
        histogram: Option<Vec<Bucketed>>,
    }

    /// Limits that keep every attribute of a case whole.
    fn whole() -> Limits {
        Limits::new().attributes(64).value(1 << 20)
    }

    /// The attribute's value a case writes as `value`.
    fn value(value: &Json) -> Value {
        match value {
            Json::String(text) => Value::from(text.as_str()),
            Json::Bool(value) => Value::from(*value),
            Json::Number(number) => number
                .as_i64()
                .map_or_else(|| Value::from(number.as_f64().unwrap()), Value::from),
            other => panic!("no attribute's value: {other}"),
        }
    }

    /// The attributes a case writes.
    fn attributes(told: &[(String, Json)]) -> Vec<(String, Value)> {
        told.iter()
            .map(|(key, told)| (key.clone(), value(told)))
            .collect()
    }

    /// The metric a case writes.
    fn metric(written: Written) -> Metric {
        let temporality = match written.temporality.as_str() {
            "delta" => Temporality::Delta,
            "cumulative" => Temporality::Cumulative,
            other => panic!("no temporality: {other}"),
        };
        let data = match (written.sum, written.histogram) {
            (Some(points), None) => Data::Sum {
                temporality,
                monotonic: true,
                points: points
                    .iter()
                    .map(|point| {
                        let value = point.value.as_i64().map_or_else(
                            || Number::Double(point.value.as_f64().unwrap()),
                            Number::Int,
                        );
                        NumberPoint::of(&Kept, whole(), attributes(&point.attributes), 0, 1, value)
                    })
                    .collect(),
            },
            (None, Some(points)) => Data::Histogram {
                temporality,
                points: points
                    .into_iter()
                    .map(|point| {
                        let counted = Counted {
                            count: point.count,
                            sum: point.sum,
                            min: None,
                            max: None,
                            buckets: point.buckets,
                        };
                        HistogramPoint::of(
                            &Kept,
                            whole(),
                            attributes(&point.attributes),
                            0,
                            1,
                            point.bounds,
                            counted,
                        )
                    })
                    .collect(),
            },
            _ => panic!("a metric is a sum or a histogram"),
        };
        Metric::new(&written.name, "", "", data)
    }

    /// `point` as `writeDataPoint` takes it, each double as ECMAScript
    /// writes it.
    fn written(point: &DataPoint) -> Json {
        let doubles: Vec<Json> = point
            .doubles()
            .iter()
            .map(|double| {
                let text = lunarlight_json::number(*double).unwrap();
                serde_json::from_str(&text).unwrap()
            })
            .collect();
        json!({
            "indexes": [point.index()],
            "blobs": point.blobs(),
            "doubles": doubles,
        })
    }

    fn answer(case: &str, input: Json) -> Json {
        assert!(
            case.starts_with("analytics/"),
            "{case}: no such kind of case"
        );
        let metric = metric(serde_json::from_value(input).unwrap());
        match data_points(&metric) {
            Ok(points) => json!({ "ok": points.iter().map(written).collect::<Vec<_>>() }),
            Err(unwritable) => json!({ "error": unwritable.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/moth-workers"),
            "moth-workers",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
