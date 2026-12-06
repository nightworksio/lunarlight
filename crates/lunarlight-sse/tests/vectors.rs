//! The shared vectors of `vectors/sse/`, run through this crate.
//!
//! # The shape of a vector
//!
//! - `parse/…`: `input` has the stream, as `stream`, its text, or as
//!   `stream_base64`, its bytes, where they are not UTF-8 or open with a
//!   byte order mark. It may have `limits`, `{ "line", "event", "held" }`,
//!   each in bytes, without which the defaults hold (16 MiB, 16 MiB and 32
//!   MiB); and `last_event_id` and `retry`, the state a resumed connection
//!   starts from, without which it is a first connection. `expect` is
//!   `{ "ok": { "events", "last_event_id", "retry" } }`: each event the
//!   stream dispatched, in order, as `{ "name", "data", "id" }`, with `id`
//!   `null` where there was none; then, once the stream has ended, the last
//!   event id, `null` where there is none, and the reconnection time the
//!   stream asked for in milliseconds, `null` where it asked for none.
//! - `write/…`: `input` is a frame, with any of `comment`, `retry` (in
//!   milliseconds), `id`, `name` and `data`. `expect` is `{ "ok": <text> }`,
//!   the frame as the stream carries it.
//!
//! An error is its kind: `line_too_long`, `event_too_large` and
//! `held_too_much` for a stream, `id_breaks_line`, `id_holds_null`,
//! `name_breaks_line` and `retry_too_long` for a frame.
//!
//! The cases of `parse/standard/` are the examples of the HTML standard's
//! section "Server-sent events", under "Parsing an event stream" and
//! "Interpreting an event stream"; the rest hold to the rules of those
//! sections one at a time.
//!
//! # Every split
//!
//! An implementation feeds each `parse/` stream whole, a byte at a time,
//! and cut in two at every byte; a stream of at most twelve bytes it feeds
//! cut in every way there is. Every way gives the answer `expect` holds,
//! the same refusal included. Each `write/` frame it reads back with
//! default limits, and the event, the last event id and the retry it reads
//! are the frame's own, its data with each line break read as `\n`.

#[cfg(test)]
mod directory {
    //! `vectors/sse/`, read when the test runs.

    /// Every vector of `vectors/sse/`, in the order of their cases.
    pub(crate) fn vectors() -> Vec<(String, String)> {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/sse");
        lunarlight_testkit::vectors::read(directory).unwrap()
    }
}

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use lunarlight_sse::{Frame, Limits, Parser, Reconnect};
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use super::directory;

    /// The longest stream fed cut in every way there is.
    const EVERY_WAY: usize = 12;

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Json,
        expect: Json,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Stream {
        #[serde(rename = "stream")]
        text: Option<String>,
        #[serde(rename = "stream_base64")]
        bytes: Option<String>,
        limits: Option<Bounds>,
        last_event_id: Option<String>,
        retry: Option<u64>,
    }

    #[derive(Deserialize, Clone, Copy)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        line: usize,
        event: usize,
        held: usize,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        comment: Option<String>,
        retry: Option<u64>,
        id: Option<String>,
        name: Option<String>,
        data: Option<String>,
    }

    /// The answer to a stream fed in `chunks`, in the vectors' shape.
    fn fed(limits: Limits, resumed: &Reconnect, chunks: &[&[u8]]) -> Json {
        let mut parser = Parser::resuming(limits, resumed);
        let mut events = Vec::new();
        for chunk in chunks {
            if let Err(error) = parser.feed(chunk, &mut events) {
                return json!({ "error": error.kind() });
            }
        }
        let reconnect = parser.finish();
        let events: Vec<Json> = events
            .iter()
            .map(|event| json!({ "name": event.name(), "data": event.data(), "id": event.id() }))
            .collect();
        let retry = reconnect
            .retry()
            .map(|wait| u64::try_from(wait.as_millis()).unwrap());
        json!({ "ok": {
            "events": events,
            "last_event_id": reconnect.last_event_id(),
            "retry": retry,
        } })
    }

    /// Every way of cutting `bytes` into chunks, as the places it is cut.
    fn every_way(length: usize) -> impl Iterator<Item = Vec<usize>> {
        let places = length.saturating_sub(1);
        (0..1_u32 << places).map(move |chosen| {
            (1..length)
                .filter(|place| chosen & (1 << (place - 1)) != 0)
                .collect()
        })
    }

    fn cut(bytes: &[u8], places: &[usize]) -> Vec<Vec<u8>> {
        let mut chunks = Vec::new();
        let mut start = 0;
        for place in places.iter().copied().chain([bytes.len()]) {
            chunks.push(bytes[start..place].to_vec());
            start = place;
        }
        chunks
    }

    /// Every split the vectors ask for gives the same answer; that answer.
    fn parsed(input: Json, case: &str) -> Json {
        let input: Stream = serde_json::from_value(input).unwrap();
        let bytes = match (input.text, input.bytes) {
            (Some(text), None) => text.into_bytes(),
            (None, Some(encoded)) => STANDARD.decode(encoded).unwrap(),
            _ => panic!("{case}: give `stream` or `stream_base64`"),
        };
        let limits = input.limits.map_or_else(Limits::default, |bounds| {
            Limits::new(bounds.line, bounds.event, bounds.held)
        });
        let mut resumed =
            Reconnect::resuming(input.last_event_id.as_deref().unwrap_or("")).unwrap();
        if let Some(retry) = input.retry {
            resumed = resumed.with_retry(Duration::from_millis(retry)).unwrap();
        }
        let whole = fed(limits, &resumed, &[&bytes]);
        let mut splits: Vec<Vec<Vec<u8>>> = vec![bytes.chunks(1).map(<[u8]>::to_vec).collect()];
        splits.extend((0..=bytes.len()).map(|place| cut(&bytes, &[place])));
        if bytes.len() <= EVERY_WAY {
            splits.extend(every_way(bytes.len()).map(|places| cut(&bytes, &places)));
        }
        for split in splits {
            let chunks: Vec<&[u8]> = split.iter().map(Vec::as_slice).collect();
            let answer = fed(limits, &resumed, &chunks);
            assert_eq!(answer, whole, "{case}: fed as {split:?}");
        }
        whole
    }

    /// The frame written, and read back as the frame it is.
    fn written(input: Json, case: &str) -> Json {
        let input: Written = serde_json::from_value(input).unwrap();
        let mut frame = Frame::new();
        if let Some(comment) = &input.comment {
            frame = frame.comment(comment);
        }
        let steps: [&dyn Fn(Frame) -> Result<Frame, lunarlight_sse::Error>; 3] = [
            &|frame| match input.retry {
                Some(retry) => frame.retry(Duration::from_millis(retry)),
                None => Ok(frame),
            },
            &|frame| match &input.id {
                Some(id) => frame.id(id),
                None => Ok(frame),
            },
            &|frame| match &input.name {
                Some(name) => frame.name(name),
                None => Ok(frame),
            },
        ];
        for step in steps {
            match step(frame) {
                Ok(next) => frame = next,
                Err(error) => return json!({ "error": error.kind() }),
            }
        }
        if let Some(data) = &input.data {
            frame = frame.data(data);
        }
        let wire = frame.write();
        let mut parser = Parser::new(Limits::default());
        let mut events = Vec::new();
        parser.feed(wire.as_bytes(), &mut events).unwrap();
        let reconnect = parser.finish();
        match &input.data {
            Some(data) => {
                assert_eq!(events.len(), 1, "{case}");
                let event = &events[0];
                let name = input.name.as_deref().filter(|name| !name.is_empty());
                assert_eq!(event.name(), name.unwrap_or("message"), "{case}");
                let joined = data.replace("\r\n", "\n").replace('\r', "\n");
                assert_eq!(event.data(), joined, "{case}");
            }
            None => assert!(events.is_empty(), "{case}"),
        }
        if let Some(id) = &input.id {
            assert_eq!(reconnect.last_event_id().unwrap_or(""), id, "{case}");
        }
        assert_eq!(
            reconnect.retry(),
            input.retry.map(Duration::from_millis),
            "{case}"
        );
        json!({ "ok": wire })
    }

    fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("parse") => parsed(input, case),
            Some("write") => written(input, case),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = directory::vectors()
            .into_iter()
            .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "sse");
            assert_eq!(vector.case, path);
            let answer = answer(&vector.case, vector.input);
            (vector.expect, answer)
        })
        .unwrap();
    }

    #[test]
    fn every_way_of_cutting_is_every_set_of_places() {
        let ways: Vec<Vec<usize>> = every_way(3).collect();
        assert_eq!(ways, [vec![], vec![1], vec![2], vec![1, 2]]);
        assert_eq!(every_way(0).count(), 1);
        assert_eq!(
            cut(b"abc", &[1, 2]),
            [b"a".to_vec(), b"b".to_vec(), b"c".to_vec()]
        );
    }
}
