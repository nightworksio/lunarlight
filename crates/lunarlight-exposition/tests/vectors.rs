//! The shared vectors of `vectors/exposition/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A family is `{ "name", "type", "samples" }`, its type by `OpenMetrics`'
//! word, with `"help"` and `"unit"` where it has them. A sample is
//! `{ "part", "labels", "value" }`: what follows the family's name in its
//! own, `""` where nothing does, its labels as pairs in their order, and its
//! value; with `"at"`, milliseconds since 1970, and `"exemplar"`,
//! `{ "labels", "value" }` and its own `"at"`, where it has them.
//!
//! - `format/…`: `input` is `{ "content_type" }`, and `expect` is
//!   `{ "ok": "text" }` or `{ "ok": "open_metrics" }`.
//! - `read/…`: `input` is `{ "format", "text" }`, or `"base64"` in place of
//!   `"text"` for bytes that are no text, with `"limits"`, any of `bytes`,
//!   `families`, `samples`, `labels` and `text_bytes`, and with
//!   `"as_written": true` where a bound and a quantile stay as they are
//!   spelled. `expect` is
//!   `{ "ok": [ … ] }`, every family, each value as Go's `%g` writes it, a
//!   text so that it may be `NaN` or infinite.
//! - `write/…`: `input` is `{ "format", "families" }`, with `"utf8": true`
//!   where names are written as they are. A value is a number, a whole one
//!   where it has no point, or a text for one that JSON has none for or
//!   that a double does not hold. `expect` is `{ "ok": <the text> }`.
//!
//! An error is its kind, and for `read/` the line it is on:
//! `{ "error": "syntax", "line": 3 }`; for `write/` the place of the family
//! refused among those handed over, counted from 0:
//! `{ "error": "written_alike", "family": 2 }`.
//!
//! # Where the cases come from
//!
//! `read/text/readme` is the example of Prometheus' documentation of the
//! format, and `read/open-metrics/every-type` is put together from the
//! examples of the `OpenMetrics` specification. What every other text reads as
//! was worked out by a reader written apart in Python after the lexers of
//! Prometheus 3.17, and every text written was written by hand from the two
//! specifications.

#[cfg(test)]
mod runner {
    use lunarlight_exposition::{
        Exemplar, Family, Format, Limits, MetricType, Part, Reading, Sample, Value, Writing, number,
    };
    use lunarlight_testkit::vectors::{Vector, described::unbase64, error_on_line};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Told {
        content_type: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ReadCase {
        format: String,
        text: Option<String>,
        base64: Option<String>,
        #[serde(default)]
        as_written: bool,
        #[serde(default)]
        limits: Bounds,
    }

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: Option<usize>,
        families: Option<usize>,
        samples: Option<usize>,
        labels: Option<usize>,
        text_bytes: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        format: String,
        #[serde(default)]
        utf8: bool,
        families: Vec<FamilyCase>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct FamilyCase {
        name: String,
        #[serde(rename = "type")]
        kind: String,
        help: Option<String>,
        unit: Option<String>,
        samples: Vec<SampleCase>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct SampleCase {
        part: String,
        labels: Vec<(String, String)>,
        value: Json,
        at: Option<i64>,
        exemplar: Option<ExemplarCase>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct ExemplarCase {
        labels: Vec<(String, String)>,
        value: Json,
        at: Option<i64>,
    }

    /// Every part a sample may be of its family.
    const PARTS: [Part; 9] = [
        Part::Value,
        Part::Total,
        Part::Bucket,
        Part::Sum,
        Part::Count,
        Part::Created,
        Part::Info,
        Part::GaugeSum,
        Part::GaugeCount,
    ];

    fn format(name: &str) -> Format {
        [Format::Text, Format::OpenMetrics]
            .into_iter()
            .find(|format| format.name() == name)
            .unwrap()
    }

    fn value(written: &Json) -> Value {
        match (written.as_i64(), written.as_f64()) {
            (Some(whole), _) => Value::from(whole),
            (None, Some(double)) => Value::from(double),
            (None, None) => {
                let text = written.as_str().unwrap();
                let whole = text.parse::<i64>().map(Value::from);
                whole.unwrap_or_else(|_| Value::from(number::read(text).unwrap()))
            }
        }
    }

    impl Bounds {
        fn limits(&self) -> Limits {
            let own = Limits::new();
            own.bytes(self.bytes.unwrap_or(own.most_bytes()))
                .families(self.families.unwrap_or(own.most_families()))
                .samples(self.samples.unwrap_or(own.most_samples()))
                .labels(self.labels.unwrap_or(own.most_labels()))
                .text_bytes(self.text_bytes.unwrap_or(own.most_text_bytes()))
        }
    }

    impl ExemplarCase {
        fn built(&self) -> Exemplar {
            let mut exemplar = Exemplar::new(value(&self.value));
            for (name, value) in &self.labels {
                exemplar = exemplar.label(name, value);
            }
            match self.at {
                Some(at) => exemplar.at(at),
                None => exemplar,
            }
        }
    }

    impl SampleCase {
        fn built(&self) -> Sample {
            let part = PARTS
                .into_iter()
                .find(|part| part.suffix() == self.part)
                .unwrap();
            let mut sample = Sample::new(part, value(&self.value));
            for (name, value) in &self.labels {
                sample = sample.label(name, value);
            }
            if let Some(at) = self.at {
                sample = sample.at(at);
            }
            match &self.exemplar {
                Some(exemplar) => sample.exemplar(exemplar.built()),
                None => sample,
            }
        }
    }

    impl FamilyCase {
        fn built(&self) -> Family {
            let kind = MetricType::written(&self.kind, Format::OpenMetrics).unwrap();
            let mut family = Family::new(&self.name, kind);
            if let Some(help) = &self.help {
                family = family.help(help);
            }
            if let Some(unit) = &self.unit {
                family = family.unit(unit);
            }
            self.samples
                .iter()
                .fold(family, |family, sample| family.sample(sample.built()))
        }
    }

    /// `described` with `key`, where there is something to hold there.
    fn with<T: Into<Json>>(mut described: Json, key: &str, held: Option<T>) -> Json {
        if let Some(held) = held {
            described[key] = held.into();
        }
        described
    }

    /// An instant, tagged where it is past what a double holds apart from its
    /// neighbour.
    fn instant(at: i64) -> Json {
        if at.unsigned_abs() < 1 << 53 {
            json!(at)
        } else {
            json!({ "$integer": at.to_string() })
        }
    }

    fn shown(family: &Family) -> Json {
        let samples: Vec<Json> = family
            .samples()
            .iter()
            .map(|sample| {
                let described = json!({
                    "part": sample.part().suffix(),
                    "labels": sample.labels(),
                    "value": number::general(sample.value()),
                });
                let exemplar = sample.beside().map(|exemplar| {
                    let described = json!({
                        "labels": exemplar.labels(),
                        "value": number::general(exemplar.value()),
                    });
                    with(described, "at", exemplar.measured_at().map(instant))
                });
                with(
                    with(described, "at", sample.measured_at().map(instant)),
                    "exemplar",
                    exemplar,
                )
            })
            .collect();
        let described = json!({
            "name": family.name(),
            "type": family.metric_type().name(),
            "samples": samples,
        });
        with(
            with(described, "help", family.described()),
            "unit",
            family.counted_in(),
        )
    }

    fn read_case(input: Json) -> Json {
        let reading: ReadCase = serde_json::from_value(input).unwrap();
        let bytes = match (&reading.text, &reading.base64) {
            (Some(text), None) => text.clone().into_bytes(),
            (None, Some(encoded)) => unbase64(encoded).unwrap(),
            _ => panic!("give `text` or `base64`"),
        };
        let mut told = Reading::new(format(&reading.format)).limits(reading.limits.limits());
        if reading.as_written {
            told = told.as_written();
        }
        match told.read(&bytes) {
            Ok(families) => json!({ "ok": families.iter().map(shown).collect::<Vec<_>>() }),
            Err(error) => error_on_line(error.kind(), Some(error.line())),
        }
    }

    fn write_case(input: Json) -> Json {
        let written: Written = serde_json::from_value(input).unwrap();
        let mut writing = match format(&written.format) {
            Format::OpenMetrics => Writing::open_metrics(),
            _ => Writing::text(),
        };
        if written.utf8 {
            writing = writing.utf8();
        }
        let families: Vec<Family> = written.families.iter().map(FamilyCase::built).collect();
        match writing.write(&families) {
            Ok(text) => json!({ "ok": text }),
            Err(error) => json!({ "error": error.kind().name(), "family": error.family() }),
        }
    }

    fn format_case(input: Json) -> Json {
        let told: Told = serde_json::from_value(input).unwrap();
        match Format::told_by(&told.content_type) {
            Ok(format) => json!({ "ok": format.name() }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/exposition"),
            "exposition",
            |vector: Vector| {
                let answer = match vector.case.split('/').next() {
                    Some("format") => format_case(vector.input),
                    Some("read") => read_case(vector.input),
                    Some("write") => write_case(vector.input),
                    _ => panic!("{}: no such kind of case", vector.case),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
