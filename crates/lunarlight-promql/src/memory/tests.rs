use lunarlight_exposition::{MetricType, Part, Sample as Scraped};
use lunarlight_testkit::answered;

use super::*;
use crate::engine::Query;
use crate::limits::Limits;
use crate::meter::Work;

fn up(job: &str) -> Labels {
    Labels::new([(NAME, "up"), ("job", job)])
}

/// What `store` has of what `query` selects from `from` to `to`.
fn found(store: &Memory, query: &str, from: i64, to: i64) -> Vec<(String, Vec<(i64, u64)>)> {
    let series = answered(store.select(selection(query, from, to))).unwrap();
    series
        .unwrap()
        .into_iter()
        .map(|series| {
            let samples = series.samples.iter();
            let samples = samples.map(|sample| (sample.at, sample.value.to_bits()));
            (series.labels.to_string(), samples.collect())
        })
        .collect()
}

fn selection(query: &str, from: i64, to: i64) -> Selection {
    let query = Query::parse(query, Limits::new()).unwrap();
    Selection {
        matchers: query.matchers().unwrap().to_vec(),
        from,
        to,
        most_series: 2,
        most_samples: 3,
        work: Work::new(100),
    }
}

fn gauge(value: f64) -> Family {
    Family::new("heat", MetricType::Gauge).sample(Scraped::new(Part::Value, value))
}

const ONE: u64 = 0x3ff0_0000_0000_0000;

#[test]
fn a_sample_is_kept_once_and_in_its_turn() {
    let store = Memory::new(MemoryLimits::new());
    assert_eq!(store.record(&up("a"), 10, 1.0), Ok(()));
    assert_eq!(store.record(&up("a"), 10, 1.0), Ok(()));
    assert_eq!(store.record(&up("a"), 10, 2.0), Err(MemoryError::TooLate));
    assert_eq!(store.record(&up("a"), 9, 1.0), Err(MemoryError::TooLate));
    assert_eq!(store.record(&up("a"), 11, 1.0), Ok(()));
    assert_eq!(store.record(&up("b"), 5, 1.0), Ok(()));
    let a = ("up{job=\"a\"}".to_owned(), vec![(10, ONE), (11, ONE)]);
    let b = ("up{job=\"b\"}".to_owned(), vec![(5, ONE)]);
    assert_eq!(found(&store, "up", 5, 11), [a.clone(), b]);
    assert_eq!(found(&store, "up", 6, 11), [a]);
    assert_eq!(found(&store, "up", 12, 20), []);
    assert_eq!(found(&store, "down", 0, 20), []);
}

#[test]
fn each_bound_holds_to_its_last_and_no_further() {
    let limits = MemoryLimits::new().series(1).samples(2).label_bytes(15);
    let store = Memory::new(limits);
    for at in 1..=3 {
        assert_eq!(store.record(&up("ab"), at, 1.0), Ok(()));
    }
    assert_eq!(
        found(&store, "up", 0, 9),
        [("up{job=\"ab\"}".to_owned(), vec![(2, ONE), (3, ONE)])]
    );
    assert_eq!(
        store.record(&up("b"), 1, 1.0),
        Err(MemoryError::Full { most: 1 })
    );
    assert_eq!(
        store.record(&up("abc"), 1, 1.0),
        Err(MemoryError::TooLong { most: 15 })
    );
    let own = MemoryLimits::default();
    assert_eq!(
        [
            own.most_series(),
            own.most_target(),
            own.most_samples(),
            own.most_label_bytes()
        ],
        [10_000, 2_000, 1_000, 4_096]
    );
}

#[test]
fn a_store_says_that_it_has_more_than_is_asked_for() {
    let store = Memory::new(MemoryLimits::new());
    for job in ["a", "b"] {
        store.record(&up(job), 1, 1.0).unwrap();
        store.record(&up(job), 2, 1.0).unwrap();
    }
    let select = |to| answered(store.select(selection("up", 0, to))).unwrap();
    assert_eq!(select(1).map(|series| series.len()), Ok(2));
    assert_eq!(select(2), Err(SamplesError::TooManySamples));
    let series = |to| answered(store.series(selection("up", 0, to))).unwrap();
    assert_eq!(series(2), Ok(vec![up("a"), up("b")]));
    store.record(&up("c"), 1, 1.0).unwrap();
    assert_eq!(select(1), Err(SamplesError::TooManySeries));
    assert_eq!(series(1), Err(SamplesError::TooManySeries));
    assert_eq!(series(0), Ok(Vec::new()));
}

#[test]
fn a_series_that_a_scrape_leaves_out_has_ended() {
    let store = Memory::new(MemoryLimits::new());
    let target = Labels::new([("job", "a")]);
    let other = Labels::new([("job", "b")]);
    assert_eq!(store.scrape(&target, &[gauge(1.0)], 10), Ok(1));
    assert_eq!(store.scrape(&other, &[gauge(1.0)], 10), Ok(1));
    assert_eq!(store.scrape(&target, &[gauge(1.0)], 20), Ok(1));
    assert_eq!(store.scrape(&target, &[], 30), Ok(0));
    assert_eq!(store.scrape(&target, &[], 40), Ok(0));
    store.lost(&other, 25);
    store.lost(&other, 35);
    let ended = STALE.to_bits();
    let a = found(&store, "heat{job=\"a\"}", 0, 99);
    assert_eq!(a[0].1, [(10, ONE), (20, ONE), (30, ended)]);
    let b = found(&store, "heat{job=\"b\"}", 0, 99);
    assert_eq!(b[0].1, [(10, ONE), (25, ended)]);
    // One that is lost at the moment of its last sample has it still.
    let third = Labels::new([("job", "c")]);
    assert_eq!(store.scrape(&third, &[gauge(1.0)], 10), Ok(1));
    store.lost(&third, 10);
    assert_eq!(found(&store, "heat{job=\"c\"}", 0, 99)[0].1, [(10, ONE)]);
}

#[test]
fn a_scrape_is_kept_whole_or_not_at_all() {
    let store = Memory::new(MemoryLimits::new().series(1));
    let target = Labels::new([("job", "a")]);
    let many = Family::new("jobs", MetricType::Gauge)
        .sample(Scraped::new(Part::Value, 1).label("q", "x"))
        .sample(Scraped::new(Part::Value, 1).label("q", "y"));
    assert_eq!(
        store.scrape(&target, &[many], 10),
        Err(MemoryError::Full { most: 1 })
    );
    assert_eq!(found(&store, "jobs", 0, 99), []);
    assert_eq!(store.scrape(&target, &[gauge(1.0)], 10), Ok(1));
    assert_eq!(
        store.scrape(&target, &[gauge(2.0)], 10),
        Err(MemoryError::TooLate)
    );
    let short = Memory::new(MemoryLimits::new().label_bytes(3));
    assert_eq!(
        short.scrape(&target, &[], 10),
        Err(MemoryError::TooLong { most: 3 })
    );
}

#[test]
fn a_sample_with_a_moment_of_its_own_is_kept_there_and_never_ended() {
    let store = Memory::new(MemoryLimits::new());
    let target = Labels::default();
    let timed = |at| {
        let sample = Scraped::new(Part::Value, 1.0).at(at);
        [Family::new("heat", MetricType::Gauge).sample(sample)]
    };
    assert_eq!(store.scrape(&target, &timed(5), 10), Ok(1));
    assert_eq!(store.scrape(&target, &timed(4), 20), Ok(1));
    assert_eq!(store.scrape(&target, &[], 30), Ok(0));
    assert_eq!(found(&store, "heat", 0, 99)[0].1, [(5, ONE)]);
}

#[test]
fn a_sample_from_far_ahead_is_left_out_and_does_not_hold_its_series() {
    let store = Memory::new(MemoryLimits::new());
    let target = Labels::default();
    let timed = |at| {
        let sample = Scraped::new(Part::Value, 1.0).at(at);
        [Family::new("heat", MetricType::Gauge).sample(sample)]
    };
    assert_eq!(store.scrape(&target, &timed(i64::MAX), 10), Ok(0));
    assert_eq!(store.scrape(&target, &timed(600_011), 10), Ok(0));
    assert_eq!(store.scrape(&target, &[gauge(1.0)], 20), Ok(1));
    assert_eq!(found(&store, "heat", 0, i64::MAX)[0].1, [(20, ONE)]);
    assert_eq!(store.scrape(&target, &timed(600_030), 30), Ok(1));
    let last = found(&store, "heat", 21, i64::MAX);
    assert_eq!(last[0].1.last(), Some(&(600_030, ONE)));
}

#[test]
fn what_is_let_go_of_takes_its_target_and_what_is_known_of_it_along() {
    let store = Memory::new(MemoryLimits::new());
    let scraped = |job: &str, families: &[Family], at| {
        store
            .scrape(&Labels::new([("job", job)]), families, at)
            .unwrap();
    };
    let wait = Family::new("wait", MetricType::Histogram)
        .sample(Scraped::new(Part::Count, 1))
        .sample(Scraped::new(Part::Sum, 1));
    let none = Family::new("wai", MetricType::Gauge).help("Of no series.");
    let bare = Family::new("wait_max", MetricType::Gauge);
    scraped("a", &[gauge(1.0)], 10);
    scraped("b", &[wait, none, bare, gauge(1.0)], 20);
    let left = || {
        let held = store.held();
        let metrics: Vec<String> = held.metadata.keys().cloned().collect();
        let brought = held.targets.values();
        let targets = brought.map(|own| [own.last.len(), own.series.len(), own.metrics.len()]);
        (metrics, targets.collect::<Vec<_>>())
    };
    let known = |metrics: &[&str]| -> Vec<String> {
        metrics.iter().map(|metric| (*metric).to_owned()).collect()
    };
    assert_eq!(
        left(),
        (
            known(&["heat", "wai", "wait", "wait_max"]),
            vec![[1, 1, 1], [3, 3, 3]]
        )
    );
    store.forget(20);
    // A name another goes on from, whatever comes after it, is kept, and so
    // is a target that was the first to say what a kept one is for.
    assert_eq!(
        left(),
        (known(&["heat", "wai", "wait"]), vec![[0, 0, 1], [3, 3, 2]])
    );
    store.forget(21);
    assert_eq!(left(), (Vec::new(), Vec::new()));
}

#[test]
fn a_target_fills_its_own_share_and_no_others() {
    let store = Memory::new(MemoryLimits::new().series(4).target(2));
    let target = |job: &str| Labels::new([("job", job)]);
    let asked = |requests: &[&str]| {
        let family = Family::new("asked", MetricType::Gauge);
        [requests.iter().fold(family, |family, request| {
            family.sample(Scraped::new(Part::Value, 1).label("request", *request))
        })]
    };
    let full = Err(MemoryError::TargetFull { most: 2 });
    assert_eq!(
        store.scrape(&target("a"), &asked(&["1", "2", "3"]), 10),
        full
    );
    assert_eq!(store.scrape(&target("a"), &asked(&["1"]), 10), Ok(1));
    assert_eq!(store.scrape(&target("a"), &asked(&["2"]), 20), Ok(1));
    // The first has ended, and takes its room all the same.
    assert_eq!(store.scrape(&target("a"), &asked(&["3"]), 30), full);
    assert_eq!(store.scrape(&target("a"), &asked(&["1", "2"]), 30), Ok(2));
    store.lost(&target("a"), 40);
    assert_eq!(store.scrape(&target("a"), &asked(&["3"]), 50), full);
    assert_eq!(store.scrape(&target("b"), &asked(&["1"]), 50), Ok(1));
    assert_eq!(store.shares(), [(target("a"), 2), (target("b"), 1)]);
    assert_eq!(store.scrape(&target("b"), &asked(&["1", "2"]), 51), Ok(2));
    store.forget(50);
    assert_eq!(store.shares()[1], (target("b"), 2));
    assert_eq!(store.scrape(&target("a"), &asked(&["3", "4"]), 60), Ok(2));
    // What is of no target is of all of them.
    let most = MemoryError::Full { most: 4 };
    assert_eq!(store.record(&up("a"), 60, 1.0), Err(most));
}

#[test]
fn a_target_says_what_its_share_of_the_metrics_are_for() {
    let store = Memory::new(MemoryLimits::new().target(2));
    let told = |names: &[&str], help: &str| -> Vec<Family> {
        let families = names.iter();
        families
            .map(|name| Family::new(*name, MetricType::Gauge).help(help))
            .collect()
    };
    let scraped = |job: &str, families: &[Family]| {
        let target = Labels::new([("job", job)]);
        assert_eq!(store.scrape(&target, families, 1), Ok(0));
        let known = answered(store.metadata(None, 9)).unwrap().unwrap();
        let known = known.into_iter().map(|it| it.metric + it.help.as_str());
        known.collect::<Vec<_>>()
    };
    assert_eq!(scraped("a", &told(&["x", "y", "z"], "1")), ["x1", "y1"]);
    assert_eq!(scraped("a", &told(&["y", "z"], "2")), ["x1", "y2"]);
    assert_eq!(scraped("b", &told(&["y", "z"], "3")), ["x1", "y3", "z3"]);
    store.lost(&Labels::new([("job", "a")]), 2);
    assert_eq!(scraped("a", &told(&["w"], "4")), ["x1", "y3", "z3"]);
}

#[test]
fn what_is_asked_is_read_as_it_was_while_more_is_kept() {
    let store = Memory::new(MemoryLimits::new().samples(2));
    store.record(&up("a"), 1, 1.0).unwrap();
    let asked = store.asked(&selection("up", 0, 9));
    store.record(&up("a"), 2, 1.0).unwrap();
    store.record(&up("a"), 3, STALE).unwrap();
    store.record(&up("b"), 3, 1.0).unwrap();
    store.forget(9);
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0].0, up("a"));
    let moments: Vec<i64> = asked[0].1.iter().map(|sample| sample.at).collect();
    assert_eq!(moments, [1]);
}

#[test]
fn a_store_asks_an_expression_of_no_more_than_it_may() {
    let store = Memory::new(MemoryLimits::new());
    for job in ["a", "b"] {
        store.record(&up(job), 1, 1.0).unwrap();
    }
    store.record(&up("late"), 9, 1.0).unwrap();
    let asked = |to, work| Selection {
        work: Work::new(work),
        ..selection("up{job=~\"b|late\"}", 0, to)
    };
    let select = |to, work| {
        let found = answered(store.select(asked(to, work))).unwrap();
        found.map(|series| series.into_iter().map(|one| one.labels).collect::<Vec<_>>())
    };
    let series = |to, work| answered(store.series(asked(to, work))).unwrap();
    let much = SamplesError::TooMuchWork;
    // Two bytes for each of the two that have a sample then.
    assert_eq!(select(1, 4), Ok(vec![up("b")]));
    assert_eq!(select(1, 3), Err(much));
    assert_eq!(series(1, 4), Ok(vec![up("b")]));
    assert_eq!(series(1, 3), Err(much));
    assert_eq!(select(9, 9), Ok(vec![up("b"), up("late")]));
    // A sample at the first moment and at the last is one of them.
    let one = answered(store.series(selection("up{job=\"b\"}", 1, 1))).unwrap();
    assert_eq!(one, Ok(vec![up("b")]));
    assert_eq!(select(9, 8), Err(much));
}

#[test]
fn a_label_the_target_has_too_is_kept_under_another_name() {
    let target = Labels::new([("job", "t"), ("exported_job", "u")]);
    let own = [("job", "a"), ("zone", "z"), ("exported_exported_job", "e")]
        .map(|(name, value)| (name.to_owned(), value.to_owned()));
    assert_eq!(
        targeted("up", &own, &target).to_string(),
        "up{exported_exported_exported_job=\"a\", exported_exported_job=\"e\", \
         exported_job=\"u\", job=\"t\", zone=\"z\"}"
    );
}

#[test]
fn what_is_old_is_let_go_of_and_makes_room() {
    let store = Memory::new(MemoryLimits::new().series(2));
    store.record(&up("a"), 10, 1.0).unwrap();
    store.record(&up("a"), 20, STALE).unwrap();
    store.record(&up("b"), 10, 1.0).unwrap();
    store.record(&up("b"), 20, 1.0).unwrap();
    store.forget(10);
    assert_eq!(found(&store, "up", 0, 10).len(), 2);
    store.forget(11);
    assert_eq!(
        found(&store, "up", 0, 99),
        [("up{job=\"b\"}".to_owned(), vec![(20, ONE)])]
    );
    assert_eq!(store.record(&up("c"), 1, 1.0), Ok(()));
}

#[test]
fn what_a_metric_is_for_is_kept_where_there_is_room() {
    let limits = MemoryLimits::new().series(2).label_bytes(20);
    let store = Memory::new(limits);
    let told = |name: &str, help: &str| {
        Family::new(name, MetricType::Gauge)
            .help(help)
            .unit("volts")
    };
    let families = [
        told("b_volts", "First."),
        told("b_volts", "Second."),
        told("a_volts", "Far too long to be kept."),
        told("a_volts", "Kept."),
        told("c_volts", "Late."),
    ];
    store.scrape(&Labels::default(), &families, 1).unwrap();
    let known = |name: Option<&str>, most| {
        let known = answered(store.metadata(name.map(str::to_owned), most)).unwrap();
        let known = known.unwrap().into_iter();
        known
            .map(|it| (it.metric, it.help, it.unit))
            .collect::<Vec<_>>()
    };
    let is = |name: &str, help: &str| (name.to_owned(), help.to_owned(), "volts".to_owned());
    assert_eq!(
        known(None, 9),
        [is("a_volts", "Kept."), is("b_volts", "Second.")]
    );
    assert_eq!(known(None, 1), [is("a_volts", "Kept.")]);
    assert_eq!(known(Some("b_volts"), 9), [is("b_volts", "Second.")]);
    assert_eq!(known(Some("c_volts"), 9), []);
}

#[test]
fn a_store_shows_how_much_it_holds_and_none_of_it() {
    let store = Memory::new(MemoryLimits::new());
    store.record(&up("hunter2"), 1, 1.0).unwrap();
    let shown = format!("{store:?}");
    assert!(shown.contains("series: 1") && !shown.contains("hunter2"));
    for (error, kind, said) in [
        (
            MemoryError::Full { most: 3 },
            "full",
            "there is room for 3 series and no more",
        ),
        (
            MemoryError::TargetFull { most: 5 },
            "target_full",
            "there is room for 5 series of one target and no more",
        ),
        (
            MemoryError::TooLong { most: 4 },
            "too_long",
            "the labels of a series are longer than 4 bytes",
        ),
        (
            MemoryError::TooLate,
            "too_late",
            "the series has a sample as late as this one",
        ),
    ] {
        assert_eq!((error.kind(), error.to_string().as_str()), (kind, said));
    }
}
