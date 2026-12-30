use lunarlight_clock::Timestamp;
use lunarlight_testkit::{StoppedClock, answered};

use super::*;
use crate::labels::Labels;
use crate::memory::{Memory, MemoryLimits};

const NOW: Timestamp = Timestamp::UNIX_EPOCH;

fn query(text: &str) -> Query {
    Query::parse(text, Limits::new()).unwrap()
}

#[test]
fn labels_that_are_made_for_an_answer_are_paid_for() {
    let store = Memory::new(MemoryLimits::new());
    let keep = |name: &str, zone: &str, at, value| {
        let labels = Labels::new([("__name__", name), ("zone", zone)]);
        store.record(&labels, at, value).unwrap();
    };
    keep("many", "", 0, 2.0);
    keep("many", "", 1, 2.0);
    keep("one", &"x".repeat(150), 0, 1.0);
    keep("one", &"y".repeat(150), 1, 1.0);
    keep("stays", "z", 0, 1.0);
    keep("stays", "z", 1, 1.0);
    let clock = StoppedClock::at(NOW);
    let engine = Engine::new(store, clock).lookback(Duration::from_millis(1));
    let asked = |text: &str, end, samples| {
        let settings = Settings {
            limits: Limits::new().samples(samples),
            ..engine.settings()
        };
        let query = query(text);
        answered(engine.range_by(settings, &query, (0, end, 1)))
            .unwrap()
            .map(|_| ())
            .map_err(|error| error.reason())
    };
    // Four samples are read and six laid out, and the labels are of 166
    // bytes at each of the two steps, though no value is left under them.
    let compared = "many < on() group_left(zone) one";
    assert_eq!(asked(compared, 1, 32), Ok(()));
    let most = 31;
    assert_eq!(asked(compared, 1, most), Err(Kind::TooManySamples { most }));
    // One is read and one laid out, the labels are of 156 bytes, and one is
    // counted.
    // Four are read and four laid out, the labels of the two are paid for once
    // while they stay matched, and two are answered.
    assert_eq!(asked("stays + stays", 1, 11), Ok(()));
    let most = 10;
    let refused = Err(Kind::TooManySamples { most });
    assert_eq!(asked("stays + stays", 1, most), refused);
    // Two are read and two laid out, the label a value is held in is paid for
    // once while the value stays, and two are counted.
    let kept = "count_values without () (\"v\", many)";
    assert_eq!(asked(kept, 1, 7), Ok(()));
    assert_eq!(asked(kept, 1, 6), Err(Kind::TooManySamples { most: 6 }));
    let counted = "count_values without () (\"v\", one)";
    assert_eq!(asked(counted, 0, 13), Ok(()));
    let most = 12;
    assert_eq!(asked(counted, 0, most), Err(Kind::TooManySamples { most }));
}

#[test]
fn a_query_is_answered_within_what_it_said_it_cost_and_no_less() {
    let store = Memory::new(MemoryLimits::new());
    let labels = Labels::new([("__name__", "a"), ("job", "x")]);
    for at in 0..2 {
        store.record(&labels, at, 1.0).unwrap();
    }
    let engine = Engine::new(store, StoppedClock::at(NOW));
    let query = query(
        "label_replace(sum_over_time(a{job=~\"x|y\"}[2ms]), \"z\", \"$1\", \"job\", \"(.)\")",
    );
    let within = |limits| {
        let settings = Settings {
            limits,
            ..engine.settings()
        };
        let instant = answered(engine.instant_by(settings, &query, 1)).unwrap();
        let range = answered(engine.range_by(settings, &query, (1, 1, 1))).unwrap();
        let told = |answer: Result<Answer, Error>| {
            answer
                .map(|answer| answer.cost)
                .map_err(|error| error.reason())
        };
        let (instant, range) = (told(instant), told(range));
        assert_eq!(instant, range);
        instant
    };
    // Two samples are read, one is worked out and the text that is put in a
    // label is of one byte, paid for as a sample. Each expression reads the
    // one byte of the label and one more.
    let cost = Cost {
        samples: 4,
        reads: 2,
        work: 4,
    };
    assert_eq!(within(Limits::new()), Ok(cost));
    let own = Limits::new().samples(4).reads(2).work(4);
    assert_eq!(within(own), Ok(cost));
    let most = 3;
    let samples = within(own.samples(most));
    assert_eq!(samples, Err(Kind::TooManySamples { most }));
    assert_eq!(within(own.work(most)), Err(Kind::TooMuchWork { most }));
    let reads = within(own.reads(1));
    assert_eq!(reads, Err(Kind::TooManyReads { most: 1 }));
}

#[test]
fn a_query_says_what_it_is_and_shows_no_part_of_itself() {
    let asked = query("up{user=\"hunter2\"}");
    assert_eq!(asked.text(), "up{user=\"hunter2\"}");
    assert_eq!(asked.result_type(), "vector");
    assert_eq!(asked.matchers().map(<[Matcher]>::len), Some(2));
    assert_eq!(format!("{asked:?}"), "Query { bytes: 18, .. }");
    for other in [
        "up offset 5m",
        "up @ 1",
        "up smoothed",
        "(up)",
        "up[5m]",
        "1",
    ] {
        assert!(query(other).matchers().is_none(), "{other}");
    }
    let long = Query::parse("up", Limits::new().query_bytes(1)).unwrap_err();
    assert_eq!((long.kind(), long.at()), ("too_long", None));
}

#[test]
fn a_series_has_no_value_at_a_step_without_a_sample() {
    let store = Memory::new(MemoryLimits::new());
    let labels = Labels::new([("__name__", "a"), ("le", "+Inf")]);
    for at in [0, 2] {
        store.record(&labels, at, 1.0).unwrap();
    }
    let engine = Engine::new(store, StoppedClock::at(NOW)).lookback(Duration::from_millis(1));
    for text in ["count_values(\"v\", a)", "histogram_quantile(0.5, a)"] {
        let answer = answered(engine.range(&query(text), 0, 2, 1)).unwrap();
        let Value::Matrix(matrix) = answer.unwrap().value else {
            panic!("a matrix")
        };
        let at: Vec<i64> = matrix[0].samples.iter().map(|sample| sample.at).collect();
        assert_eq!((matrix.len(), at), (1, vec![0, 2]), "{text}");
    }
}

#[test]
fn what_no_step_changes_is_worked_out_once() {
    let store = Memory::new(MemoryLimits::new());
    let labels = Labels::new([("__name__", "a")]);
    store.record(&labels, 0, 1.0).unwrap();
    let engine = Engine::new(store, StoppedClock::at(NOW));
    let cost = |text: &str| {
        let answer = answered(engine.range(&query(text), 0, 9, 1)).unwrap();
        answer.unwrap().cost.samples
    };
    // One is read, one laid out and one added up, and ten are answered.
    assert_eq!(cost("sum(a @ 0)"), 13);
    // One is read, and ten are laid out and ten added up.
    assert_eq!(cost("sum(a)"), 21);
}

#[test]
fn an_answer_has_no_more_series_than_it_may() {
    let store = Memory::new(MemoryLimits::new());
    for name in ["a", "b"] {
        let labels = Labels::new([("__name__", name), ("job", name)]);
        store.record(&labels, 0, 1.0).unwrap();
    }
    let kinds = |most| {
        let limits = Limits::new().series(most);
        let engine = Engine::new(&store, StoppedClock::at(NOW)).limits(limits);
        // Each selector finds one.
        let query = query("a or b");
        let instant = answered(engine.instant(&query, 0)).unwrap();
        let range = answered(engine.range(&query, 0, 0, 1)).unwrap();
        [instant, range].map(|answer| answer.map(|_| ()).map_err(|error| error.reason()))
    };
    assert_eq!(kinds(2), [Ok(()), Ok(())]);
    let refused = Err(Kind::TooManySeries { most: 1 });
    assert_eq!(kinds(1), [refused, refused]);
}

#[test]
fn a_comparison_that_answers_a_number_has_no_name_to_group_by() {
    let store = Memory::new(MemoryLimits::new());
    for (name, job) in [("a", "1"), ("b", "2")] {
        let labels = Labels::new([("__name__", name), ("job", job)]);
        store.record(&labels, 0, 1.0).unwrap();
    }
    let engine = Engine::new(store, StoppedClock::at(NOW));
    let query = query("count by (__name__) ({job=~\".+\"} == bool {job=~\".+\"})");
    let answer = answered(engine.instant(&query, 0)).unwrap().unwrap();
    let Value::Vector(vector) = answer.value else {
        panic!("a vector")
    };
    let counted: Vec<f64> = vector.iter().map(|(_, sample)| sample.value).collect();
    assert_eq!(counted, [2.0]);
}

#[test]
fn a_number_to_keep_that_no_machine_counts_is_refused() {
    let store = Memory::new(MemoryLimits::new());
    let labels = Labels::new([("__name__", "kept")]);
    store.record(&labels, 0, 1.0).unwrap();
    store
        .record(&labels, 1, -9_223_372_036_854_775_808.0)
        .unwrap();
    let engine = Engine::new(store, StoppedClock::at(NOW)).lookback(Duration::from_millis(1));
    let query = query("topk(scalar(kept), kept)");
    let answer = answered(engine.range(&query, 0, 1, 1)).unwrap();
    assert_eq!(answer.unwrap_err().reason(), Kind::Parameter);
}

#[test]
fn an_engine_is_shared_between_threads_with_what_it_waits_for() {
    fn sendable<T: Send>(held: T) -> T {
        held
    }
    let store = Memory::new(MemoryLimits::new());
    let engine = sendable(Engine::new(store, StoppedClock::at(NOW)));
    let asked = query("1");
    let instant = answered(sendable(engine.instant(&asked, 5)))
        .unwrap()
        .unwrap();
    assert_eq!(instant.value, Value::Scalar(Sample { at: 5, value: 1.0 }));
    let range = answered(sendable(engine.range(&asked, 0, 2, 1)))
        .unwrap()
        .unwrap();
    let Value::Matrix(matrix) = range.value else {
        panic!("a matrix")
    };
    assert_eq!(matrix[0].samples.len(), 3);
}

#[test]
fn a_length_of_no_time_is_the_shortest_there_is() {
    assert_eq!(milliseconds(Duration::ZERO), 1);
    assert_eq!(milliseconds(Duration::from_micros(1_999)), 1);
    assert_eq!(milliseconds(Duration::from_secs(2)), 2_000);
    assert_eq!(milliseconds(Duration::MAX), i64::MAX);
}
