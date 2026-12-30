//! What an engine and the API over it do with a store that fails, answers
//! late, or answers more than it was asked for.
//!
//! They are here and not beside the engine, as the store of `testkit` is one
//! of the crate as others build it.

#[cfg(test)]
mod stores {
    use std::time::Duration;

    use lunarlight_clock::{Clock, Timestamp};
    use lunarlight_exposition::MetricType;
    use lunarlight_promql::{
        Api, Endpoint, Engine, Kind, Labels, Limits, Metadata, Query, Sample, SamplesError, Series,
    };
    use lunarlight_testkit::{FakeSamples, StoppedClock, StoppedTimer, answered};

    fn series(job: &str, samples: &[(i64, f64)]) -> Series {
        let samples = samples.iter().map(|(at, value)| Sample {
            at: *at,
            value: *value,
        });
        Series {
            labels: Labels::new([("__name__", "a"), ("job", job)]),
            samples: samples.collect(),
        }
    }

    /// `text` read as a query, whatever the limits it is then asked within.
    fn query(text: &str) -> Query {
        let read = Query::parse(text, Limits::new());
        read.unwrap()
    }

    #[test]
    fn a_store_is_asked_once_for_each_selector_and_for_no_more_than_is_left() {
        let store = FakeSamples::default().with(series("x", &[(1_000, 1.0), (2_000, 2.0)]));
        let limits = Limits::new().series(7).samples(100);
        let engine = Engine::new(store, StoppedClock::default()).limits(limits);
        let answer = answered(engine.instant(&query("a + a offset 1s"), 2_000)).unwrap();
        assert!(answer.is_ok());
        let asked = engine.samples().asked().into_iter().map(|asked| {
            (
                asked.from(),
                asked.to(),
                asked.most_series(),
                asked.most_samples(),
            )
        });
        assert_eq!(
            asked.collect::<Vec<_>>(),
            [(-297_999, 2_000, 7, 100), (-298_999, 1_000, 7, 98)]
        );
    }

    #[test]
    fn a_store_that_answers_more_than_it_was_asked_for_is_refused() {
        let asked = |limits: Limits, fails: Option<SamplesError>| {
            let store = FakeSamples::default()
                .with(series("x", &[(0, 1.0)]))
                .with(series("y", &[(0, 1.0)]))
                .unbounded();
            if let Some(error) = fails {
                store.fail_next(error);
            }
            let engine = Engine::new(store, StoppedClock::default()).limits(limits);
            answered(engine.instant(&query("a"), 0))
                .unwrap()
                .map_err(|error| (error.reason(), error.at()))
                .map(|_| ())
        };
        let own = Limits::new();
        assert_eq!(asked(own, None), Ok(()));
        assert_eq!(
            asked(own.series(1), None),
            Err((Kind::TooManySeries { most: 1 }, Some(0)))
        );
        assert_eq!(
            asked(own.samples(1), None),
            Err((Kind::TooManySamples { most: 1 }, Some(0)))
        );
        for (failed, kind) in [
            (
                SamplesError::TooManySeries,
                Kind::TooManySeries { most: 50_000 },
            ),
            (
                SamplesError::TooManySamples,
                Kind::TooManySamples { most: 10_000_000 },
            ),
            (
                SamplesError::TooMuchWork,
                Kind::TooMuchWork { most: 50_000_000 },
            ),
            (
                SamplesError::Unavailable,
                Kind::Samples(SamplesError::Unavailable),
            ),
        ] {
            assert_eq!(asked(own, Some(failed)), Err((kind, Some(0))));
        }
    }

    #[test]
    fn a_query_has_only_so_much_time() {
        let asked = |seconds| {
            let clock = StoppedClock::default();
            let timer = StoppedTimer::new(&clock);
            let store = FakeSamples::default().late(Duration::from_secs(3), &timer);
            let limits = Limits::new().time(Duration::from_secs(seconds));
            let engine = Engine::new(store, clock).limits(limits);
            timer.ran(engine.instant(&query("a"), 0)).unwrap()
        };
        assert!(asked(3).is_ok());
        assert_eq!(asked(2).unwrap_err().reason(), Kind::TimedOut);
    }

    #[test]
    fn the_time_is_looked_at_within_one_series() {
        /// A clock on which a second passes each time it is looked at.
        struct Ticking(StoppedClock);

        impl Clock for Ticking {
            fn now(&self) -> Timestamp {
                self.0.advance(Duration::from_secs(1));
                self.0.now()
            }
        }

        let asked = |end| {
            let store = FakeSamples::default().with(series("x", &[(0, 1.0)]));
            let limits = Limits::new().time(Duration::from_secs(30));
            let engine = Engine::new(store, Ticking(StoppedClock::default())).limits(limits);
            answered(engine.range(&query("sum_over_time(a[1h])"), 0, end, 1))
                .unwrap()
                .map(|_| ())
                .map_err(|error| error.reason())
        };
        assert_eq!(asked(9), Ok(()));
        assert_eq!(asked(99), Err(Kind::TimedOut));
    }

    #[test]
    fn an_answer_does_not_depend_on_the_order_a_store_has() {
        let first = |jobs: [&str; 2]| {
            let store = jobs.into_iter().fold(FakeSamples::default(), |store, job| {
                store.with(series(job, &[(0, 1.0)]))
            });
            let engine = Engine::new(store, StoppedClock::default());
            answered(engine.instant(&query("topk(1, a)"), 0))
                .unwrap()
                .unwrap()
                .value
        };
        assert_eq!(first(["x", "y"]), first(["y", "x"]));
    }

    /// The status and the body of what an API within `limits` answers, over a
    /// store of nothing that takes five seconds, and fails first where it
    /// `fails`.
    fn replied(
        limits: Limits,
        fails: Option<SamplesError>,
        path: &str,
        query: &str,
    ) -> (u16, String) {
        let clock = StoppedClock::default();
        let timer = StoppedTimer::new(&clock);
        let store = FakeSamples::default().late(Duration::from_secs(5), &timer);
        if let Some(error) = fails {
            store.fail_next(error);
        }
        let api = Api::new(Engine::new(store, clock).limits(limits));
        let endpoint = Endpoint::at(path).unwrap();
        let reply = timer.ran(api.answer(&endpoint, query, b"")).unwrap();
        (reply.status, reply.body)
    }

    fn failed(kind: &str, why: &str) -> String {
        format!("{{\"status\":\"error\",\"errorType\":\"{kind}\",\"error\":\"{why}\"}}")
    }

    #[test]
    fn a_store_that_fails_is_told_as_prometheus_tells_it() {
        let gone = Some(SamplesError::Unavailable);
        let why = "the samples cannot be reached";
        for (path, query, status, kind) in [
            ("query", "query=up", 500, "internal"),
            ("series", "match[]=up", 422, "execution"),
            ("labels", "", 422, "execution"),
            ("label/job/values", "", 422, "execution"),
            ("metadata", "", 422, "execution"),
        ] {
            let found = replied(Limits::new(), gone, path, query);
            let told = if path == "query" {
                failed(kind, &format!("1:1: {why}"))
            } else {
                failed(kind, why)
            };
            assert_eq!(found, (status, told), "{path}");
        }
    }

    #[test]
    fn of_each_metric_as_much_is_told_as_the_request_says_and_none_is_no_limit() {
        // Two targets that say something else of one metric.
        let said = |help: &str| Metadata {
            metric: "up".to_owned(),
            metric_type: MetricType::Gauge,
            help: help.to_owned(),
            unit: String::new(),
        };
        let store = FakeSamples::default()
            .with_metadata(said("one"))
            .with_metadata(said("two"));
        let api = Api::new(Engine::new(store, StoppedClock::default()));
        let told = |query: &str| {
            let reply = answered(api.answer(&Endpoint::Metadata, query, b"")).unwrap();
            ["one", "two"].map(|help| reply.body.contains(help))
        };
        assert_eq!(told("limit_per_metric=1"), [true, false]);
        for all in [
            "",
            "limit_per_metric=0",
            "limit_per_metric=-1",
            "limit_per_metric=2",
        ] {
            assert_eq!(told(all), [true, true], "{all}");
        }
    }

    #[test]
    fn a_query_that_takes_longer_than_the_request_says_is_a_timeout() {
        let asked = |timeout| {
            let query = format!("query=up{timeout}");
            replied(Limits::new(), None, "query", &query)
        };
        assert_eq!(asked("").0, 200);
        assert_eq!(asked("&timeout=5").0, 200);
        assert_eq!(asked("&timeout=0").0, 200);
        let late = failed("timeout", "1:1: the query took longer than it may");
        assert_eq!(asked("&timeout=4s"), (503, late));
        // Nor does a request get more than the engine gives.
        let own = Limits::new().time(Duration::from_secs(4));
        let (status, _) = replied(own, None, "query", "query=up&timeout=1h");
        assert_eq!(status, 503);
    }

    #[test]
    fn every_match_of_a_request_has_its_time_together() {
        let limits = Limits::new().time(Duration::from_secs(9));
        let late = failed("timeout", "the query took longer than it may");
        for path in ["series", "labels", "label/job/values"] {
            let asked = |query| replied(limits, None, path, query);
            assert_eq!(asked("match[]=a").0, 200, "{path}");
            let both = asked("match[]=a&match[]=b");
            assert_eq!(both, (503, late.clone()), "{path}");
        }
    }

    #[test]
    fn a_request_has_only_so_many_matches_and_fields() {
        let asked = |expressions, path, query: &str| {
            let limits = Limits::new().expressions(expressions);
            replied(limits, Some(SamplesError::Failed), path, query)
        };
        let (status, body) = asked(1, "series", "match[]=a&match[]=b");
        assert_eq!(status, 400);
        assert!(body.contains("\\\"match[]\\\": there are more than the 1 that are read"));
        let (status, body) = asked(2, "series", "match[]={a=~\"b\",c=~\"d\"}&match[]=e");
        assert_eq!((status, body.contains("could not be read")), (422, true));
        let (status, body) = asked(
            2,
            "series",
            "match[]={a=~\"b\",c=~\"d\"}&match[]={e=~\"f\"}",
        );
        assert_eq!(status, 400);
        assert!(body.contains("the query has more regular expressions than the 0"));
        let (status, body) = asked(1, "query", &"a&".repeat(100_000));
        assert_eq!(status, 400);
        assert!(body.contains("error parsing form values: "));
    }
}
