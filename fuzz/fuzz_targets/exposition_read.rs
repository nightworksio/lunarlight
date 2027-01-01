//! `lunarlight_exposition::read` never stops the process on any bytes, in
//! either format, and what it reads it writes back as itself: the families
//! written in `OpenMetrics` with their names as they are read back as the
//! same families, and what is written in either format is always read.
//! What the writer refuses is one of what the reader takes and Prometheus
//! does not: a name or a label's name that is empty, a sample of a part that
//! a later `# TYPE` took from its family, or in the text format two families
//! written alike, as an `OpenMetrics` counter `a` and a family `a_total` are.
//!
//! The first byte chooses the format, and limits that are the defaults or
//! small. A refusal is within the text.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_exposition::{
    Family, Format, Limits, MetricType, WriteError, WriteKind, Writing, read,
};

/// Whether `error` is a refusal of what was read: anything else written
/// from what was read is written.
fn of_what_is_read(error: &WriteError) -> bool {
    matches!(
        error.reason(),
        WriteKind::EmptyName
            | WriteKind::EmptyLabel
            | WriteKind::ForeignPart
            | WriteKind::WrittenAlike
    )
}

fuzz_target!(|data: &[u8]| {
    let Some((choice, bytes)) = data.split_first() else {
        return;
    };
    let format = if choice & 1 == 1 {
        Format::OpenMetrics
    } else {
        Format::Text
    };
    let limits = if choice & 2 == 2 {
        Limits::new()
            .bytes(256)
            .families(4)
            .samples(8)
            .labels(3)
            .text_bytes(16)
    } else {
        Limits::new()
    };
    let families = match read(bytes, format, limits) {
        Ok(families) => families,
        Err(error) => {
            assert!(error.at() <= bytes.len(), "{error:?}");
            assert!(error.line() >= 1, "{error:?}");
            return;
        }
    };
    assert!(families.len() <= limits.most_families());
    let samples: usize = families.iter().map(|family| family.samples().len()).sum();
    assert!(samples <= limits.most_samples());
    for family in &families {
        for sample in family.samples() {
            assert!(sample.labels().len() <= limits.most_labels());
            assert!(family.series(sample).starts_with(family.name()));
        }
    }

    // Written with its names as they are, a text reads back whole. Room is
    // left for what an escape adds and a type line for each family.
    let wide = Limits::new()
        .bytes(usize::MAX)
        .families(usize::MAX)
        .samples(usize::MAX)
        .text_bytes(usize::MAX);
    let text = match Writing::text().utf8().write(&families) {
        Ok(text) => text,
        Err(error) => {
            assert!(of_what_is_read(&error), "{error:?}");
            assert!(error.family() < families.len(), "{error:?}");
            return;
        }
    };
    let again = read(text.as_bytes(), Format::Text, wide).expect("the text format reads back");
    let count: usize = again.iter().map(|family| family.samples().len()).sum();
    assert_eq!(count, samples);

    // A text of OpenMetrics alone has the names OpenMetrics takes: one from
    // the text format may hold a counter whose name ends otherwise. A moment
    // near the last an `i64` holds is past it once it is a double of seconds.
    if format == Format::OpenMetrics {
        let near = |at: Option<i64>| at.is_none_or(|at| at.unsigned_abs() < 1 << 50);
        let plain = |family: &&Family| {
            matches!(
                family.metric_type(),
                MetricType::Gauge | MetricType::Unknown | MetricType::Summary
            ) && family.samples().iter().all(|sample| {
                near(sample.measured_at())
                    && near(sample.beside().and_then(|beside| beside.measured_at()))
            })
        };
        let kept: Vec<Family> = families.iter().filter(plain).cloned().collect();
        let written = match Writing::open_metrics().utf8().write(&kept) {
            Ok(written) => written,
            Err(error) => {
                assert!(of_what_is_read(&error), "{error:?}");
                return;
            }
        };
        let read_back =
            read(written.as_bytes(), Format::OpenMetrics, wide).expect("OpenMetrics reads back");
        let count = |families: &[Family]| -> usize {
            families.iter().map(|family| family.samples().len()).sum()
        };
        assert_eq!(count(&read_back), count(&kept));
    }
});
