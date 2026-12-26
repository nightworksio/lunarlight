//! One stream of events, and what it keeps to be resumed.

use std::collections::VecDeque;
use std::fmt;
use std::time::Duration;

use lunarlight_json::{New, Options, Value, parse_unique};
use lunarlight_sse::Frame;

use super::id::EventId;
use crate::error::{Error, Reason};
use crate::limits::Limits;
use crate::revision::Revision;
use crate::wire::{MOST_COUNTED, counted};

/// One stream of events: the answer to a post, or what a client listens
/// on. It numbers its events, and keeps the last of them, so a client that
/// lost the connection is sent what it missed.
///
/// It is a value and no more: the application keeps it, by its session
/// and its number, where and for as long as it sees fit, and writes it
/// with [`expose`](Self::expose) to keep it elsewhere than in memory.
#[derive(Clone, PartialEq, Eq)]
pub struct Stream {
    number: u32,
    /// The place of the next event, counted from one.
    next: u64,
    /// The place of the last event kept no more: a client that saw less
    /// cannot be sent all it missed.
    floor: u64,
    /// The messages kept, each with its place, in order.
    kept: VecDeque<(u64, String)>,
    /// The bytes of the messages kept.
    bytes: usize,
    most_events: usize,
    most_bytes: usize,
}

/// Its number and how much it keeps, never a message.
impl fmt::Debug for Stream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Stream")
            .field("number", &self.number)
            .field("next", &self.next)
            .field("floor", &self.floor)
            .field("kept", &self.kept.len())
            .finish_non_exhaustive()
    }
}

impl Stream {
    /// The stream `number` of a session, with no event yet, keeping as
    /// many events and as many bytes of them as `limits` take.
    #[must_use]
    pub const fn new(number: u32, limits: Limits) -> Self {
        Self {
            number,
            next: 1,
            floor: 0,
            kept: VecDeque::new(),
            bytes: 0,
            most_events: limits.most_events(),
            most_bytes: limits.most_held(),
        }
    }

    /// The stream's number, which each of its event ids begins with.
    #[must_use]
    pub const fn number(&self) -> u32 {
        self.number
    }

    /// How many messages it keeps.
    #[must_use]
    pub fn kept(&self) -> usize {
        self.kept.len()
    }

    /// The event a stream opens with from `2025-11-25` on: an id and no
    /// data, so a client has an id to resume by before any message.
    /// Nothing in a revision before.
    ///
    /// # Errors
    ///
    /// As [`event`](Self::event).
    pub fn prime(&mut self, revision: Revision) -> Result<Option<String>, Error> {
        if revision < Revision::November2025 {
            return Ok(None);
        }
        let place = self.place()?;
        self.framed(place, "").map(Some)
    }

    /// `message` as the stream's next event, which is kept for a client
    /// that resumes, with the oldest forgotten where the stream then keeps
    /// more than its limits take.
    ///
    /// # Errors
    ///
    /// [`Reason::TooMany`] where the stream has had as many events as an
    /// id can count.
    pub fn event(&mut self, message: &str) -> Result<String, Error> {
        let place = self.place()?;
        let frame = self.framed(place, message)?;
        self.kept.push_back((place, message.to_owned()));
        self.bytes = self.bytes.saturating_add(message.len());
        while (self.kept.len() > self.most_events || self.bytes > self.most_bytes)
            && let Some((gone, message)) = self.kept.pop_front()
        {
            self.bytes = self.bytes.saturating_sub(message.len());
            self.floor = gone;
        }
        Ok(frame)
    }

    /// The events after `last`, the last a client saw, as it is sent them
    /// when it resumes.
    ///
    /// # Errors
    ///
    /// [`Reason::Forgotten`] where `last` is of another stream, is no
    /// event this stream has had, or is before one it keeps no more, so
    /// the client would miss a message and not know.
    pub fn replay(&self, last: EventId) -> Result<Vec<String>, Error> {
        let seen = last.sequence();
        if last.stream() != self.number || seen < self.floor || seen >= self.next {
            return Err(Error::new(Reason::Forgotten));
        }
        self.kept
            .iter()
            .filter(|(place, _)| *place > seen)
            .map(|(place, message)| self.framed(*place, message))
            .collect()
    }

    /// The place of the next event, taken.
    fn place(&mut self) -> Result<u64, Error> {
        let place = self.next;
        if place > MOST_COUNTED {
            return Err(Error::new(Reason::TooMany));
        }
        self.next = place.saturating_add(1);
        Ok(place)
    }

    /// The event at `place` with `data`, as a stream of events writes it.
    fn framed(&self, place: u64, data: &str) -> Result<String, Error> {
        let id = EventId::new(self.number, place).to_string();
        let frame = Frame::message(data).id(&id);
        // An id of digits and a `-` breaks no line.
        let frame = frame.map_err(|_| Error::new(Reason::EventId))?;
        Ok(frame.write())
    }

    /// The stream as JSON, to keep and to [`restore`](Self::restore). It
    /// holds the messages kept, whole, so it is kept as they are.
    #[must_use]
    pub fn expose(&self) -> String {
        let places: Vec<String> = self
            .kept
            .iter()
            .map(|(place, _)| place.to_string())
            .collect();
        let kept = self
            .kept
            .iter()
            .zip(&places)
            .map(|((_, message), place)| New::Array(vec![New::Number(place), New::String(message)]))
            .collect();
        let (number, next, floor) = (
            self.number.to_string(),
            self.next.to_string(),
            self.floor.to_string(),
        );
        New::Object(vec![
            ("stream", New::Number(&number)),
            ("next", New::Number(&next)),
            ("floor", New::Number(&floor)),
            ("kept", New::Array(kept)),
        ])
        .compact()
    }

    /// The stream `state` writes, as [`expose`](Self::expose) wrote it,
    /// keeping as much as `limits` take.
    ///
    /// # Errors
    ///
    /// [`Reason::State`] where it is not what a stream writes: no JSON
    /// within the limits, a member missing or of another kind, places
    /// that do not rise between the floor and the next, or more kept than
    /// the limits take.
    pub fn restore(state: &str, limits: Limits) -> Result<Self, Error> {
        Self::read(state, limits).ok_or_else(|| Error::new(Reason::State))
    }

    /// As [`restore`](Self::restore), with nothing where it refuses.
    fn read(state: &str, limits: Limits) -> Option<Self> {
        let document = parse_unique(state, &Options::new().limits(limits.json())).ok()?;
        let Value::Object(object) = document.root().value() else {
            return None;
        };
        let count = |key: &str, most: u64| match object.get(key)?.value() {
            Value::Number(written) => counted(written, most),
            _ => None,
        };
        let number = u32::try_from(count("stream", u64::from(u32::MAX))?).ok()?;
        let next = count("next", MOST_COUNTED.saturating_add(1))?;
        let floor = count("floor", MOST_COUNTED)?;
        let Value::Array(items) = object.get("kept")?.value() else {
            return None;
        };
        let mut stream = Self::new(number, limits);
        let mut last = floor;
        for item in items.items() {
            let Value::Array(pair) = item.value() else {
                return None;
            };
            let Value::Number(written) = pair.get(0)?.value() else {
                return None;
            };
            let place = counted(written, MOST_COUNTED).filter(|place| *place > last)?;
            let message = pair.get(1)?.as_str()?;
            if pair.len() != 2 {
                return None;
            }
            stream.bytes = stream.bytes.saturating_add(message.len());
            stream.kept.push_back((place, message.to_owned()));
            last = place;
        }
        let within = stream.kept.len() <= stream.most_events && stream.bytes <= stream.most_bytes;
        if object.len() != 4 || next == 0 || last >= next || !within {
            return None;
        }
        stream.next = next;
        stream.floor = floor;
        Some(stream)
    }
}

/// The event that tells a client how long to wait before it connects
/// again, as a server sends before it closes a stream it means the client
/// to resume.
///
/// # Errors
///
/// [`Reason::Retry`] where `wait` is longer than an event can say.
pub fn retry(wait: Duration) -> Result<String, Error> {
    let frame = Frame::new().retry(wait);
    Ok(frame.map_err(|_| Error::new(Reason::Retry))?.write())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(events: usize, held: usize) -> Stream {
        Stream::new(3, Limits::new().events(events).held(held))
    }

    fn id(text: &str) -> EventId {
        EventId::read(text).unwrap()
    }

    #[test]
    fn events_are_numbered_from_one_under_the_streams_number() {
        let mut stream = stream(8, 64);
        assert_eq!(stream.number(), 3);
        assert_eq!(stream.event("{}").unwrap(), "id: 3-1\ndata: {}\n\n");
        assert_eq!(stream.event("[1]").unwrap(), "id: 3-2\ndata: [1]\n\n");
        assert_eq!(stream.kept(), 2);
        assert_eq!(
            Stream::new(0, Limits::new()).event("a").unwrap(),
            "id: 0-1\ndata: a\n\n"
        );
    }

    #[test]
    fn a_stream_is_primed_from_november_2025_on() {
        let mut stream = stream(8, 64);
        assert_eq!(stream.prime(Revision::March2025).unwrap(), None);
        assert_eq!(stream.prime(Revision::June2025).unwrap(), None);
        assert_eq!(
            stream.prime(Revision::November2025).unwrap().as_deref(),
            Some("id: 3-1\ndata:\n\n")
        );
        // The priming event takes a place and is no message to keep.
        assert_eq!(stream.kept(), 0);
        assert_eq!(stream.event("a").unwrap(), "id: 3-2\ndata: a\n\n");
        assert_eq!(stream.replay(id("3-1")).unwrap(), ["id: 3-2\ndata: a\n\n"]);
    }

    #[test]
    fn a_client_that_resumes_is_sent_what_it_missed() {
        let mut stream = stream(8, 64);
        for message in ["a", "b", "c"] {
            stream.event(message).unwrap();
        }
        assert_eq!(
            stream.replay(id("3-1")).unwrap(),
            ["id: 3-2\ndata: b\n\n", "id: 3-3\ndata: c\n\n"]
        );
        assert_eq!(stream.replay(id("3-0")).unwrap().len(), 3);
        assert_eq!(stream.replay(id("3-3")).unwrap().len(), 0);
        // Another stream's event, and one this stream never had.
        assert_eq!(stream.replay(id("2-1")).unwrap_err().kind(), "forgotten");
        assert_eq!(stream.replay(id("4-1")).unwrap_err().kind(), "forgotten");
        assert_eq!(stream.replay(id("3-4")).unwrap_err().kind(), "forgotten");
    }

    #[test]
    fn the_oldest_is_forgotten_past_the_limits() {
        let mut stream = stream(2, 64);
        for message in ["a", "b", "c", "d"] {
            stream.event(message).unwrap();
        }
        assert_eq!(stream.kept(), 2);
        assert_eq!(stream.replay(id("3-1")).unwrap_err().kind(), "forgotten");
        assert_eq!(stream.replay(id("3-0")).unwrap_err().kind(), "forgotten");
        assert_eq!(stream.replay(id("3-2")).unwrap().len(), 2);
        assert_eq!(stream.replay(id("3-3")).unwrap(), ["id: 3-4\ndata: d\n\n"]);

        // By bytes as well: four are kept, and a fifth pushes one out.
        let mut stream = Stream::new(3, Limits::new().events(8).held(4));
        stream.event("ab").unwrap();
        stream.event("cd").unwrap();
        assert_eq!(stream.kept(), 2);
        assert_eq!(stream.replay(id("3-0")).unwrap().len(), 2);
        stream.event("e").unwrap();
        assert_eq!(stream.kept(), 2);
        assert_eq!(stream.replay(id("3-0")).unwrap_err().kind(), "forgotten");
        assert_eq!(stream.replay(id("3-1")).unwrap().len(), 2);
        // A message longer than all a stream keeps is written and not kept.
        assert_eq!(stream.event("fghij").unwrap(), "id: 3-4\ndata: fghij\n\n");
        assert_eq!(stream.kept(), 0);
        assert_eq!(stream.replay(id("3-3")).unwrap_err().kind(), "forgotten");
        assert_eq!(stream.replay(id("3-4")).unwrap().len(), 0);
    }

    #[test]
    fn a_stream_is_written_and_read_back_the_same() {
        let mut stream = stream(2, 64);
        assert_eq!(
            stream.expose(),
            r#"{"stream":3,"next":1,"floor":0,"kept":[]}"#
        );
        for message in ["a", "{\"b\":1}", "c"] {
            stream.event(message).unwrap();
        }
        let state = stream.expose();
        assert_eq!(
            state,
            r#"{"stream":3,"next":4,"floor":1,"kept":[[2,"{\"b\":1}"],[3,"c"]]}"#
        );
        let limits = Limits::new().events(2).held(64);
        let mut back = Stream::restore(&state, limits).unwrap();
        assert_eq!(back, stream);
        assert_eq!(back.event("d").unwrap(), "id: 3-4\ndata: d\n\n");
        assert_eq!(back.replay(id("3-2")).unwrap().len(), 2);
        assert_eq!(back.replay(id("3-1")).unwrap_err().kind(), "forgotten");
    }

    #[test]
    fn a_state_that_is_no_streams_is_refused() {
        let limits = Limits::new().events(2).held(4);
        for good in [
            r#"{"stream":0,"next":1,"floor":0,"kept":[]}"#,
            r#"{"stream":4294967295,"next":9007199254740992,"floor":9007199254740990,"kept":[[9007199254740991,"a"]]}"#,
            r#"{"stream":1,"next":4,"floor":1,"kept":[[2,"ab"],[3,"cd"]]}"#,
            r#"{"stream":1,"next":9,"floor":0,"kept":[]}"#,
        ] {
            let stream = Stream::restore(good, limits).unwrap();
            assert_eq!(stream.expose(), good);
        }
        for bad in [
            "",
            "[]",
            r#"{"stream":1,"next":1,"floor":0}"#,
            r#"{"stream":1,"next":1,"kept":[]}"#,
            r#"{"stream":1,"floor":0,"kept":[]}"#,
            r#"{"next":1,"floor":0,"kept":[]}"#,
            r#"{"stream":1,"next":1,"floor":0,"kept":[],"more":1}"#,
            r#"{"stream":1,"next":1,"next":1,"floor":0,"kept":[]}"#,
            r#"{"stream":4294967296,"next":1,"floor":0,"kept":[]}"#,
            r#"{"stream":"1","next":1,"floor":0,"kept":[]}"#,
            r#"{"stream":1,"next":0,"floor":0,"kept":[]}"#,
            r#"{"stream":1,"next":9007199254740993,"floor":0,"kept":[]}"#,
            r#"{"stream":1,"next":1.0,"floor":0,"kept":[]}"#,
            r#"{"stream":1,"next":1,"floor":1,"kept":[]}"#,
            r#"{"stream":1,"next":2,"floor":-1,"kept":[]}"#,
            r#"{"stream":1,"next":4,"floor":0,"kept":{}}"#,
            r#"{"stream":1,"next":4,"floor":0,"kept":[1]}"#,
            r#"{"stream":1,"next":4,"floor":0,"kept":[[1]]}"#,
            r#"{"stream":1,"next":4,"floor":0,"kept":[["1","a"]]}"#,
            r#"{"stream":1,"next":4,"floor":0,"kept":[[1,2]]}"#,
            r#"{"stream":1,"next":4,"floor":0,"kept":[[1,"a",3]]}"#,
            r#"{"stream":1,"next":4,"floor":1,"kept":[[1,"a"]]}"#,
            r#"{"stream":1,"next":4,"floor":0,"kept":[[2,"a"],[2,"b"]]}"#,
            r#"{"stream":1,"next":4,"floor":0,"kept":[[2,"a"],[1,"b"]]}"#,
            r#"{"stream":1,"next":3,"floor":0,"kept":[[3,"a"]]}"#,
            r#"{"stream":1,"next":9,"floor":0,"kept":[[1,"a"],[2,"b"],[3,"c"]]}"#,
            r#"{"stream":1,"next":9,"floor":0,"kept":[[1,"abc"],[2,"de"]]}"#,
        ] {
            assert_eq!(
                Stream::restore(bad, limits).unwrap_err().kind(),
                "bad_state",
                "{bad}"
            );
        }
    }

    #[test]
    fn a_stream_counts_no_further_than_an_id_can() {
        let limits = Limits::new();
        let last = r#"{"stream":1,"next":9007199254740991,"floor":0,"kept":[]}"#;
        let mut stream = Stream::restore(last, limits).unwrap();
        assert_eq!(
            stream.event("a").unwrap(),
            "id: 1-9007199254740991\ndata: a\n\n"
        );
        assert_eq!(stream.event("b").unwrap_err().kind(), "too_many");
        assert_eq!(
            stream.prime(Revision::LATEST).unwrap_err().kind(),
            "too_many"
        );
        assert_eq!(stream.kept(), 1);
    }

    #[test]
    fn a_wait_is_said_in_milliseconds() {
        assert_eq!(
            retry(Duration::from_millis(1500)).unwrap(),
            "retry: 1500\n\n"
        );
        assert_eq!(retry(Duration::ZERO).unwrap(), "retry: 0\n\n");
        assert_eq!(retry(Duration::MAX).unwrap_err().kind(), "bad_retry");
    }

    #[test]
    fn a_stream_prints_how_much_it_keeps_and_not_what() {
        let mut stream = stream(8, 64);
        stream.event("hunter2").unwrap();
        assert_eq!(
            format!("{stream:?}"),
            "Stream { number: 3, next: 2, floor: 0, kept: 1, .. }"
        );
    }
}
