//! `lunarlight_promql` never stops the process on any query, and what it
//! answers is within its limits: every sample is at a step that was asked
//! for, and the series of a range are in order.
//!
//! The first byte chooses the moment, and the rest is the query.

#![no_main]

use std::sync::LazyLock;
use std::time::Duration;

use libfuzzer_sys::fuzz_target;
use lunarlight_clock::SystemClock;
use lunarlight_port::poll_once;
use lunarlight_promql::{
    Answer, Engine, Labels, Limits, Memory, MemoryLimits, Query, STALE, Value,
};
use std::task::Poll;

/// A counter, a gauge, two series of a histogram and one that ends.
static ENGINE: LazyLock<Engine<Memory, SystemClock>> = LazyLock::new(|| {
    let store = Memory::new(MemoryLimits::new());
    let series: [(&str, &str, [f64; 6]); 5] = [
        ("a_total", "", [0.0, 2.0, 5.0, 1.0, 4.0, 9.0]),
        ("b", "", [1.0, f64::NAN, -3.0, f64::INFINITY, 0.0, 1e300]),
        ("h_bucket", "1", [0.0, 1.0, 2.0, 2.0, 3.0, 3.0]),
        ("h_bucket", "+Inf", [0.0, 1.0, 4.0, 1.0, 6.0, 6.0]),
        ("e", "", [1.0, 2.0, STALE, 4.0, 5.0, STALE]),
    ];
    for (name, bound, values) in series {
        let labels = Labels::new([("__name__", name), ("le", bound), ("job", "x")]);
        for (at, value) in (0..).step_by(15_000).zip(values) {
            store.record(&labels, at, value).expect("it is in order");
        }
    }
    Engine::new(store, SystemClock).limits(limits())
});

fn limits() -> Limits {
    Limits::new()
        .query_bytes(512)
        .depth(24)
        .expressions(4)
        .compiled(64 * 1024)
        .steps(16)
        .series(16)
        .samples(4_096)
        .reads(65_536)
        .time(Duration::from_secs(5))
}

fn checked(answer: &Answer, asked: impl Fn(i64) -> bool) {
    assert!(answer.warnings.len() <= 11 && answer.infos.len() <= 11);
    match &answer.value {
        Value::Vector(vector) => {
            assert!(vector.len() <= 16);
            assert!(vector.iter().all(|(_, sample)| asked(sample.at)));
        }
        Value::Matrix(matrix) => {
            assert!(matrix.len() <= 16);
            assert!(matrix.iter().all(|series| !series.samples.is_empty()));
            assert!(matrix.is_sorted_by(|one, other| one.labels <= other.labels));
        }
        _ => {}
    }
}

fuzz_target!(|data: &[u8]| {
    let Some((moment, text)) = data.split_first() else {
        return;
    };
    let Ok(text) = std::str::from_utf8(text) else {
        return;
    };
    let query = match Query::parse(text, limits()) {
        Ok(query) => query,
        Err(error) => {
            assert!(error.reason().is_of_query(), "{error:?}");
            assert!(error.at().is_none_or(|at| at <= text.len()), "{error:?}");
            return;
        }
    };
    let at = i64::from(*moment) * 500;
    let Poll::Ready(instant) = poll_once(ENGINE.instant(&query, at)) else {
        panic!("a store in memory answers at once");
    };
    if let Ok(answer) = &instant {
        checked(answer, |found| found == at);
    }
    let Poll::Ready(range) = poll_once(ENGINE.range(&query, at, at + 40_000, 10_000)) else {
        panic!("a store in memory answers at once");
    };
    if let Ok(answer) = &range {
        checked(answer, |_| true);
        let Value::Matrix(matrix) = &answer.value else {
            panic!("a range is answered with a matrix");
        };
        for series in matrix {
            let on_a_step =
                |found: i64| (at..=at + 40_000).contains(&found) && (found - at) % 10_000 == 0;
            assert!(series.samples.iter().all(|sample| on_a_step(sample.at)));
            assert!(series.samples.is_sorted_by(|one, other| one.at < other.at));
        }
    }
});
