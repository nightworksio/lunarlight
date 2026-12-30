use lunarlight_clock::Timestamp;
use lunarlight_testkit::{StoppedClock, answered};

use super::*;
use crate::limits::Limits;
use crate::memory::{Memory, MemoryLimits};

#[test]
fn a_reply_says_what_it_cost_where_it_was_worked_out() {
    let store = Memory::new(MemoryLimits::new());
    let up = Labels::new([("__name__", "up"), ("job", "a")]);
    store.record(&up, 0, 1.0).unwrap();
    let api = Api::new(Engine::new(store, StoppedClock::at(Timestamp::UNIX_EPOCH)));
    let cost = |path, query| {
        let endpoint = Endpoint::at(path).unwrap();
        let reply = answered(api.answer(&endpoint, query, b"")).unwrap();
        reply.cost.map(|cost| (cost.samples, cost.reads, cost.work))
    };
    // A sample is read and one worked out, and an expression reads the one
    // byte of the label and one more.
    let matched = "match[]=up{job=~\"a|b\"}";
    assert_eq!(cost("query", "query=up{job=~\"a|b\"}"), Some((2, 0, 2)));
    let range = "query=up{job=~\"a|b\"}&start=0&end=1&step=1";
    assert_eq!(cost("query_range", range), Some((3, 0, 2)));
    for path in ["series", "labels", "label/job/values"] {
        assert_eq!(cost(path, matched), Some((0, 0, 2)), "{path}");
    }
    assert_eq!(cost("metadata", ""), None);
    assert_eq!(cost("query", "query=up("), None);
}

#[test]
fn what_several_matches_find_is_bounded_together() {
    let store = Memory::new(MemoryLimits::new());
    for name in ["a", "b"] {
        let labels = Labels::new([("__name__", name)]);
        store.record(&labels, 0, 1.0).unwrap();
    }
    let status = |most, matched| {
        let limits = Limits::new().series(most);
        let clock = StoppedClock::at(Timestamp::UNIX_EPOCH);
        let api = Api::new(Engine::new(&store, clock).limits(limits));
        let reply = answered(api.answer(&Endpoint::Series, matched, b"")).unwrap();
        let full = reply.body.contains("more series than the 1");
        assert!(!reply.body.contains("warnings"), "{}", reply.body);
        (reply.status, full)
    };
    assert_eq!(status(1, "match[]=a"), (200, false));
    // As many as are asked for are all of them.
    assert_eq!(status(2, "match[]=a&match[]=b&limit=2"), (200, false));
    assert_eq!(status(1, "match[]=a&match[]=b"), (422, true));
}

#[test]
fn an_endpoint_is_asked_with_its_methods() {
    let both = [Method::Get, Method::Post];
    for (path, endpoint, methods) in [
        ("query", Endpoint::Query, both.as_slice()),
        ("query_range", Endpoint::QueryRange, &both),
        ("series", Endpoint::Series, &both),
        ("labels", Endpoint::Labels, &both),
        ("metadata", Endpoint::Metadata, &[Method::Get]),
        (
            "label/a/b/values",
            Endpoint::LabelValues("a/b".to_owned()),
            &[Method::Get],
        ),
    ] {
        assert_eq!(endpoint.methods(), methods, "{path}");
        assert_eq!(Endpoint::at(path), Some(endpoint));
    }
    for path in ["", "query/", "label/values", "label/a", "values", "rules"] {
        assert_eq!(Endpoint::at(path), None, "{path}");
    }
    assert_eq!(Reply::CONTENT_TYPE, "application/json");
}
