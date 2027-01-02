use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use http::header::{CACHE_CONTROL, CONTENT_TYPE};
use http::{Request, StatusCode};
use lunarlight_port::poll_once;
use lunarlight_testkit::{Counted, StoppedTimer, poll_with};

use super::*;
use crate::testing::{answered, kind, unwired};
use crate::{App, Held};

/// A `GET` of `/events` with `headers`.
fn asked(headers: &[(&str, &str)]) -> Request<Vec<u8>> {
    let mut request = Request::get("/events");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    request.body(Vec::new()).unwrap()
}

/// The stream `response` holds.
fn events(mut response: crate::Response) -> Events {
    match Connection::taken(&mut response) {
        Some(Connection::Events(events)) => events,
        other => panic!("no stream of events: {other:?}"),
    }
}

/// An application whose `/events` answers with the stream that `answer`
/// makes of each request's, which it hands `kept` the publisher of.
fn streaming(kept: &Arc<Mutex<Vec<Publisher>>>) -> App<(), Held> {
    let kept = Arc::clone(kept);
    App::new(())
        .events("/events", move |stream: EventStream| {
            let kept = Arc::clone(&kept);
            async move {
                let (publisher, events) = stream.channel(2);
                kept.lock().unwrap().push(publisher);
                events
            }
        })
        .unwrap()
}

/// What `writing` writes next, as text, each wait the timer is asked for
/// passed.
fn next(timer: &StoppedTimer, writing: &mut Writing) -> Option<String> {
    let piece = timer.ran(writing.piece()).unwrap();
    piece.map(|bytes| String::from_utf8(bytes).unwrap())
}

#[test]
fn a_stream_is_answered_200_as_text_event_stream_kept_by_no_cache() {
    let kept = Arc::default();
    let response = answered(&streaming(&kept), asked(&[]));
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[CONTENT_TYPE], "text/event-stream");
    assert_eq!(response.headers()[CACHE_CONTROL], "no-store");
    assert_eq!(response.headers()["x-accel-buffering"], "no");
    assert_eq!(response.body().len(), 0);
    let events = events(response);
    assert_eq!(events.every(), HEARTBEAT);
}

#[test]
fn each_event_published_is_written_in_order_and_the_stream_ends_once_its_publishers_go() {
    let kept: Arc<Mutex<Vec<Publisher>>> = Arc::default();
    let timer = StoppedTimer::default();
    let mut writing = events(answered(&streaming(&kept), asked(&[]))).writing(timer.clone());
    let publisher = kept.lock().unwrap().pop().unwrap();
    let other = publisher.clone();
    publisher.try_send(&Frame::message("one")).unwrap();
    other
        .try_send(&Frame::message("two\nlines").id("2").unwrap())
        .unwrap();
    assert_eq!(next(&timer, &mut writing).unwrap(), "data: one\n\n");
    assert_eq!(
        next(&timer, &mut writing).unwrap(),
        "id: 2\ndata: two\ndata: lines\n\n"
    );
    drop(publisher);
    other.try_send(&Frame::message("three")).unwrap();
    drop(other);
    assert_eq!(next(&timer, &mut writing).unwrap(), "data: three\n\n");
    assert_eq!(next(&timer, &mut writing), None);
    assert!(timer.waits().is_empty(), "no heartbeat was due");
}

#[test]
fn a_quiet_stream_is_kept_open_by_a_comment_each_heartbeat() {
    let kept: Arc<Mutex<Vec<Publisher>>> = Arc::default();
    let timer = StoppedTimer::default();
    let events = events(answered(&streaming(&kept), asked(&[])));
    let mut writing = events
        .heartbeat(Duration::from_secs(5))
        .writing(timer.clone());
    assert_eq!(next(&timer, &mut writing).unwrap(), ":\n\n");
    kept.lock().unwrap()[0]
        .try_send(&Frame::message("news"))
        .unwrap();
    assert_eq!(next(&timer, &mut writing).unwrap(), "data: news\n\n");
    assert_eq!(next(&timer, &mut writing).unwrap(), ":\n\n");
    assert_eq!(
        timer.waits(),
        [Duration::from_secs(5), Duration::from_secs(5)]
    );
}

#[test]
fn a_heartbeat_is_a_second_apart_at_least_and_fifteen_unless_it_is_set() {
    let kept: Arc<Mutex<Vec<Publisher>>> = Arc::default();
    let events = events(answered(&streaming(&kept), asked(&[])));
    assert_eq!(events.every(), Duration::from_secs(15));
    assert_eq!(
        events.heartbeat(Duration::from_millis(10)).every(),
        Duration::from_secs(1)
    );
}

#[test]
fn a_stream_that_asks_for_a_retry_writes_it_first() {
    let kept: Arc<Mutex<Vec<Publisher>>> = Arc::default();
    let timer = StoppedTimer::default();
    let events = events(answered(&streaming(&kept), asked(&[])));
    let mut writing = events
        .retry(Duration::from_millis(2500))
        .unwrap()
        .writing(timer.clone());
    kept.lock().unwrap()[0]
        .try_send(&Frame::message("first"))
        .unwrap();
    assert_eq!(next(&timer, &mut writing).unwrap(), "retry: 2500\n\n");
    assert_eq!(next(&timer, &mut writing).unwrap(), "data: first\n\n");
    let too_long =
        Duration::from_millis(lunarlight_sse::MOST_RETRY).saturating_add(Duration::from_millis(1));
    let events = events_of(&kept);
    let refused = events.retry(too_long).map(drop);
    assert_eq!(refused.unwrap_err().kind(), "retry_too_long");
}

/// Another stream of the application of `kept`.
fn events_of(kept: &Arc<Mutex<Vec<Publisher>>>) -> Events {
    events(answered(&streaming(kept), asked(&[])))
}

#[test]
fn a_stream_keeps_no_more_than_its_capacity_and_holds_its_publisher_back() {
    let kept: Arc<Mutex<Vec<Publisher>>> = Arc::default();
    let timer = StoppedTimer::default();
    let mut writing = events_of(&kept).writing(timer.clone());
    let publisher = kept.lock().unwrap().pop().unwrap();
    publisher.try_send(&Frame::message("1")).unwrap();
    publisher.try_send(&Frame::message("2")).unwrap();
    assert_eq!(
        publisher.try_send(&Frame::message("3")),
        Err(EventError::Full)
    );
    let third = Frame::message("3");
    let mut sending = Box::pin(publisher.send(&third));
    assert_eq!(poll_once(sending.as_mut()), Poll::Pending);
    assert_eq!(next(&timer, &mut writing).unwrap(), "data: 1\n\n");
    assert_eq!(poll_once(sending.as_mut()), Poll::Ready(Ok(())));
    // Polled again once it was sent, it sends nothing more: the stream,
    // full again, would have held it back.
    assert_eq!(poll_once(sending.as_mut()), Poll::Ready(Ok(())));
    assert_eq!(next(&timer, &mut writing).unwrap(), "data: 2\n\n");
    assert_eq!(next(&timer, &mut writing).unwrap(), "data: 3\n\n");
}

#[test]
fn a_held_back_publisher_is_woken_once_when_its_stream_has_room() {
    let kept: Arc<Mutex<Vec<Publisher>>> = Arc::default();
    let events = events_of(&kept);
    let publisher = kept.lock().unwrap().pop().unwrap();
    publisher.try_send(&Frame::message("1")).unwrap();
    publisher.try_send(&Frame::message("2")).unwrap();
    let third = Frame::message("3");
    let mut sending = Box::pin(publisher.send(&third));
    let (counted, waker) = Counted::waker();
    // Polled twice by the same task, it is kept to be woken once.
    assert_eq!(poll_with(sending.as_mut(), &waker), Poll::Pending);
    assert_eq!(poll_with(sending.as_mut(), &waker), Poll::Pending);
    assert_eq!(counted.woken(), 0);
    let (_, reader) = Counted::waker();
    let read = events.pipe.poll_next(&Context::from_waker(&reader));
    assert_eq!(read, Poll::Ready(Some("data: 1\n\n".to_owned())));
    assert_eq!(counted.woken(), 1);
    assert_eq!(poll_with(sending.as_mut(), &waker), Poll::Ready(Ok(())));
}

#[test]
fn a_waiting_reader_is_woken_once_its_last_publisher_goes_and_not_before() {
    let kept: Arc<Mutex<Vec<Publisher>>> = Arc::default();
    let events = events_of(&kept);
    let publisher = kept.lock().unwrap().pop().unwrap();
    let other = publisher.clone();
    let (counted, reader) = Counted::waker();
    let context = Context::from_waker(&reader);
    assert_eq!(events.pipe.poll_next(&context), Poll::Pending);
    drop(other);
    assert_eq!(counted.woken(), 0, "a publisher still holds it open");
    drop(publisher);
    assert_eq!(counted.woken(), 1);
    assert_eq!(events.pipe.poll_next(&context), Poll::Ready(None));
}

#[test]
fn a_capacity_is_held_between_one_and_the_most_waiting() {
    let held = |capacity: usize| {
        let stream = EventStream {
            last_event_id: None,
        };
        let (publisher, events) = stream.channel(capacity);
        let kept = (0..=MOST_WAITING)
            .take_while(|_| publisher.try_send(&Frame::message("x")).is_ok())
            .count();
        drop(events);
        kept
    };
    assert_eq!(held(0), 1);
    assert_eq!(held(5), 5);
    assert_eq!(held(10_000), MOST_WAITING);
}

#[test]
fn a_publisher_is_told_once_its_stream_s_client_went() {
    let kept: Arc<Mutex<Vec<Publisher>>> = Arc::default();
    let events = events_of(&kept);
    let publisher = kept.lock().unwrap().pop().unwrap();
    publisher.try_send(&Frame::message("1")).unwrap();
    publisher.try_send(&Frame::message("2")).unwrap();
    let third = Frame::message("3");
    let mut sending = Box::pin(publisher.send(&third));
    assert_eq!(poll_once(sending.as_mut()), Poll::Pending);
    assert!(!publisher.is_gone());
    drop(events);
    assert!(publisher.is_gone());
    assert_eq!(
        poll_once(sending.as_mut()),
        Poll::Ready(Err(EventError::Gone))
    );
    assert_eq!(
        publisher.try_send(&Frame::message("4")),
        Err(EventError::Gone)
    );
    assert_eq!(format!("{publisher:?}"), "Publisher { gone: true }");
}

#[test]
fn an_event_longer_than_a_stream_takes_is_refused() {
    let kept: Arc<Mutex<Vec<Publisher>>> = Arc::default();
    let _events = events_of(&kept);
    let publisher = kept.lock().unwrap().pop().unwrap();
    let long = Frame::message(&"x".repeat(MOST_EVENT));
    let refused = publisher.try_send(&long);
    assert_eq!(refused, Err(EventError::TooLong { most: MOST_EVENT }));
    assert_eq!(
        poll_once(publisher.send(&long)),
        Poll::Ready(Err(EventError::TooLong { most: MOST_EVENT }))
    );
    let fits = Frame::message(&"x".repeat(MOST_EVENT.saturating_sub("data: \n\n".len())));
    assert_eq!(publisher.try_send(&fits), Ok(()));
}

#[test]
fn a_stream_produced_by_its_handler_writes_what_it_produced_and_ends() {
    let timer = StoppedTimer::default();
    let app = App::new(())
        .events("/events", |stream: EventStream| async move {
            stream.produced(1, |publisher| async move {
                for word in ["a", "b", "c"] {
                    if publisher.send(&Frame::message(word)).await.is_err() {
                        return;
                    }
                }
            })
        })
        .unwrap();
    let mut writing = events(answered(&app, asked(&[]))).writing(timer.clone());
    let mut written = Vec::new();
    while let Some(piece) = next(&timer, &mut writing) {
        written.push(piece);
    }
    assert_eq!(written, ["data: a\n\n", "data: b\n\n", "data: c\n\n"]);
}

#[test]
fn another_publisher_of_a_stream_holds_it_open_until_it_is_dropped_too() {
    let timer = StoppedTimer::default();
    let app = App::new(())
        .events("/events", |stream: EventStream| async move {
            stream.produced(1, |publisher| async move {
                let _sent = publisher.send(&Frame::message("first")).await;
            })
        })
        .unwrap();
    let events = events(answered(&app, asked(&[])));
    let kept = events.publisher();
    let mut writing = events.writing(timer.clone());
    assert_eq!(next(&timer, &mut writing).unwrap(), "data: first\n\n");
    kept.try_send(&Frame::message("later")).unwrap();
    assert_eq!(next(&timer, &mut writing).unwrap(), "data: later\n\n");
    drop(kept);
    assert_eq!(next(&timer, &mut writing), None);
    assert!(timer.waits().is_empty(), "no heartbeat was due");
}

#[test]
fn a_reconnecting_client_names_the_event_it_read_last() {
    let seen: Arc<Mutex<Vec<Option<String>>>> = Arc::default();
    let app = {
        let seen = Arc::clone(&seen);
        App::new(())
            .events("/events", move |stream: EventStream| {
                seen.lock()
                    .unwrap()
                    .push(stream.last_event_id().map(str::to_owned));
                async move { stream.channel(1).1 }
            })
            .unwrap()
    };
    for headers in [
        vec![],
        vec![("last-event-id", "41")],
        vec![("last-event-id", "")],
    ] {
        assert_eq!(answered(&app, asked(&headers)).status(), StatusCode::OK);
    }
    assert_eq!(*seen.lock().unwrap(), [None, Some("41".to_owned()), None]);
    for headers in [
        vec![("last-event-id", "1"), ("last-event-id", "2")],
        vec![("last-event-id", " padded")],
    ] {
        let refused = answered(&app, asked(&headers));
        assert_eq!(refused.status(), StatusCode::BAD_REQUEST);
        assert_eq!(kind(&refused), "unreadable");
    }
    assert_eq!(seen.lock().unwrap().len(), 3);
}

#[test]
fn a_stream_asked_for_on_a_route_that_holds_none_is_the_application_s_fault() {
    let app = App::new(())
        .get("/events", |stream: EventStream| async move {
            stream.channel(1).1
        })
        .unwrap();
    let mut refused = answered(&app, asked(&[]));
    assert_eq!(refused.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(kind(&refused), "unwired");
    assert!(Connection::taken(&mut refused).is_none());
    assert_eq!(
        unwired(app),
        ["GET /events takes a stream of events, which `App::events` gives"]
    );
}

#[test]
fn nothing_a_stream_carries_is_shown() {
    let kept: Arc<Mutex<Vec<Publisher>>> = Arc::default();
    let events = events_of(&kept);
    kept.lock().unwrap()[0]
        .try_send(&Frame::message("tok-4f9a"))
        .unwrap();
    let shown = format!("{events:?}");
    assert!(!shown.contains("tok-4f9a"));
    assert!(shown.contains("waiting: 1"));
    let writing = events.writing(StoppedTimer::default());
    assert_eq!(
        format!("{writing:?}"),
        "Writing { events: Events { waiting: 1, heartbeat: 15s, produced: false, .. }, .. }"
    );
    let stream = EventStream {
        last_event_id: Some("tok-4f9a".to_owned()),
    };
    assert_eq!(format!("{stream:?}"), "EventStream { resuming: true }");
}

#[test]
fn each_reason_an_event_was_not_published_has_its_kind_and_sentence() {
    for (unsent, kind, said) in [
        (
            EventError::Full,
            "full",
            "the stream keeps as many unread events as it may",
        ),
        (EventError::Gone, "gone", "the stream's client went"),
        (
            EventError::TooLong { most: 8 },
            "too_long",
            "the event is longer than the 8 bytes a stream takes",
        ),
    ] {
        assert_eq!(unsent.kind(), kind);
        assert_eq!(unsent.to_string(), said);
    }
}
