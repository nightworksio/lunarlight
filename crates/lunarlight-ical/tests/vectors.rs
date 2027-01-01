//! The shared vectors of `vectors/ical/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A calendar file is a JSON string, its line ends as they are, or under
//! `base64` where it is not UTF-8. A time is written as the vectors write
//! one in each of its four forms:
//!
//! - `{ "date": "2026-12-24" }`, a whole day;
//! - `{ "floating": "2026-12-24T09:00:00" }`, a wall-clock time in no zone;
//! - `{ "utc": "2026-12-24T08:00:00Z" }`, a moment;
//! - `{ "zoned": "2026-12-24T09:00:00", "zone": "Europe/Amsterdam" }`, a
//!   wall-clock time in the zone its `TZID` names.
//!
//! A length is its one spelling, such as `"PT1H30M"` or `"-P1W"`. A
//! component is `{ "name", "properties", "components" }`, and a property
//! `{ "name", "value" }`, its value as it is written, with `"params"`, a
//! list of `{ "name", "values" }`, where it has any. Names are in upper
//! case.
//!
//! - `fold/…`: `input` is `{ "line" }`, and `expect` is `{ "ok": <the line
//!   folded> }`.
//! - `escape/…`: `input` is `{ "text" }`, and `expect` is `{ "ok": <the
//!   text escaped> }`.
//! - `unescape/…`: `input` is `{ "value" }`, and `expect` is `{ "ok": <the
//!   text the value says> }`.
//! - `read/…`: `input` is `{ "text" }` or `{ "base64" }`, with `"limits"`,
//!   any of `bytes`, `line_bytes`, `components`, `properties`, `params`
//!   and `depth`, where it sets its own. `expect` is `{ "ok": [ … ] }`,
//!   every calendar the file holds as a component.
//! - `events/…`: `input` is as for `read/`, and `expect` is
//!   `{ "ok": [ … ] }`, every event of every calendar, in order, each an
//!   object of the parts it has: `uid`, `stamp` (a time in UTC), `sequence`,
//!   `start`, `end`, `duration`, `summary`, `description`, `location`,
//!   `url`, `status` (`tentative`, `confirmed` or `cancelled`),
//!   `transparency` (`opaque` or `transparent`), `rules` (each rule in its
//!   one spelling), `rdates` (each a time, or `{ "period": { "start" } }`
//!   with `"end"` or `"duration"`), `exdates`, `recurrence_id` with
//!   `"range": "this_and_future"` where it says so, `extra`, its other
//!   properties, `alarms`, and `components`, the other components it
//!   holds. An alarm is an object of the parts it has: `action` (the word
//!   RFC 5545 writes, in lower case, such as `display`), `trigger`
//!   (`{ "offset" }`, a length, with `"related": "end"` where it is set from
//!   the end, or `{ "at" }`, an instant), `repeat` and `duration`,
//!   `summary`, `description`, `extra` and `components`. Where an event
//!   cannot be read, it is `{ "ok": { "events", "unread" } }`, those that
//!   can, and why each other cannot, an error as below; or, with `"strict":
//!   true` in `input`, the first of those errors.
//! - `write/…`: `input` is `{ "product", "properties", "events",
//!   "components" }`, the last three lists that may be left out: the
//!   calendar's own properties after `VERSION` and `PRODID`, its events, and
//!   its other components, and `"free_busy"`, its free/busy answers, as
//!   `freebusy/` reads one, `uid` and `stamp` required, written after its
//!   events. A property to write is `{ "name", "params" }`
//!   with one of `"text"` (escaped), `"texts"` (a list, each escaped) or
//!   `"raw"` (written as it is); `params` may be left out. An event to
//!   write is as `events/` writes one, `uid` and `stamp` required, its
//!   `extra` and `components` written as properties and components to
//!   write are, and its `alarms` as `events/` reads them. With `"zones"`, a
//!   list of names, the calendar is given a
//!   `VTIMEZONE` for each zone its events name, from a database that knows
//!   those names alone. `expect` is `{ "ok": <the file> }`.
//! - `rule/…`: `input` is `{ "text" }`, an `RRULE`'s value, and `expect` is
//!   `{ "ok": <its one spelling> }`.
//! - `expand/…`: `input` is `{ "text", "zones", "from", "until" }`, a file,
//!   the names the caller's database knows (each read from the IANA
//!   database), and a window of instants, with `"floating"`, the zone a
//!   time with none is read in where it is not UTC. `expect` is
//!   `{ "ok": { "occurrences", "cut_short" } }`, each occurrence
//!   `{ "start", "end", "recurrence_id", "summary" }`, the last two where it
//!   has them; with `"tally": true` in `input`, `{ "ok": { "count",
//!   "first", "last", "cut_short" } }` instead. Where an event is passed
//!   over, `"unread"` is beside them, why each cannot be read, an error as
//!   below; or, with `"strict": true` in `input`, the first of those errors.
//! - `freebusy/…`: `input` is as for `read/`, and `expect` is
//!   `{ "ok": [ … ] }`, every free/busy answer of every calendar, in order,
//!   each an object of the parts it has: `uid`, `stamp`, `start` and `end`
//!   (each an instant), `periods`, each `{ "type", "from", "until" }` with
//!   the type the word RFC 5545 writes, in lower case, such as
//!   `busy-tentative`, `extra` and `components`.
//! - `alarm/…`: `input` is as for `expand/`, and `expect` is
//!   `{ "ok": { "fired", "cut_short" } }`, each firing `{ "at", "alarm",
//!   "repeat", "start", "summary" }`: the instant, which of its event's
//!   alarms it is and which repeat, the start of the time it is set from
//!   where it is set from one, and its event's summary where it has one;
//!   with `"tally": true`, `"unread"` and `"strict": true` as for
//!   `expand/`.
//! - `busy/…`: `input` is as for `expand/`, and `expect` is
//!   `{ "ok": { "periods", "cut_short" } }`, each period as `freebusy/`
//!   writes one, with `"unread"` as for `expand/`: what is taken at least.
//!   With `"strict": true`, it is what is taken and no less, so an event that
//!   cannot be read is refused, and then an answer cut short, `cut_short`.
//! - `vtimezone/…`: `input` is `{ "zone", "years" }`, a zone of the IANA
//!   database and the first and last year, and `expect` is `{ "ok": <a
//!   calendar of the product -//Example//Test//EN holding the zone's
//!   VTIMEZONE> }`.
//!
//! An error is its kind, with where it is where it is anywhere: the first
//! byte from 0 of the content line it is about, a byte order mark counted,
//! and the line from 1 that content line starts on:
//! `{ "error": "syntax", "at": 40, "line": 3 }`. The kinds are `too_large`,
//! `line_too_long`, `too_many_components`, `too_many_properties`,
//! `too_many_params`, `too_deep`, `not_text`, `syntax`, `unclosed`,
//! `mismatched`, `outside`, `empty`, `not_calendar`, `value`,
//! `end_and_duration`, `zone` and `cut_short` for a file read, and `year`, `name`,
//! `control`, `recurrence` and `zone` for a calendar written.
//!
//! # Where the cases come from
//!
//! The files are RFC 5545's own examples, files as calendar applications
//! export them, and hostile ones. Every escaped text, every fold and every
//! file written was worked out by hand from RFC 5545 and RFC 6868. Every
//! event's texts and times were read again with Python's `icalendar`, which
//! answers alike but where these read a lower-case `t` or `z` in a time and
//! pass over a `TZID` on a time in UTC.
//!
//! Every rule read, every expansion and every zone written, every alarm and
//! every free/busy answer read, written and fired, and every busy time, was
//! worked out by a model of its own in Python, its zones read through
//! `zoneinfo`. Every example of RFC 5545's alarms and free/busy answers is
//! among them.
//! Every example of RFC 5545's section 3.8.5.3 is among the expansions, and
//! each of them, as every other case of a rule alone, was expanded again
//! with `python-dateutil`, which answers alike but where a start the rule
//! does not name is not counted as the first time, as RFC 5545 counts it.

#[cfg(test)]
#[path = "vectors/read.rs"]
mod read;

#[cfg(test)]
#[path = "vectors/write.rs"]
mod write;

#[cfg(test)]
#[path = "vectors/expand.rs"]
mod expand;

#[cfg(test)]
mod runner {
    use lunarlight_ical::{Error, escaped, fold, unescaped};
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    use crate::expand::{alarm_fired, busy, expand};
    use crate::read::{events, free_busy, read};
    use crate::write::{rule, vtimezone, write};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Folded {
        line: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Escaped {
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Unescaped {
        value: String,
    }

    /// A refusal as a vector expects it: its kind, and its byte and its
    /// line where it is anywhere.
    pub(crate) fn refused(error: Error) -> Json {
        match error.place() {
            Some(place) => {
                json!({ "error": error.kind(), "at": place.offset(), "line": place.line() })
            }
            None => json!({ "error": error.kind() }),
        }
    }

    fn answer(case: &str, input: Json) -> Json {
        match case.split('/').next() {
            Some("fold") => {
                let input: Folded = serde_json::from_value(input).unwrap();
                json!({ "ok": fold(&input.line) })
            }
            Some("escape") => {
                let input: Escaped = serde_json::from_value(input).unwrap();
                json!({ "ok": escaped(&input.text) })
            }
            Some("unescape") => {
                let input: Unescaped = serde_json::from_value(input).unwrap();
                json!({ "ok": unescaped(&input.value) })
            }
            Some("read") => read(input),
            Some("events") => events(input),
            Some("write") => write(input),
            Some("rule") => rule(input),
            Some("expand") => expand(input),
            Some("vtimezone") => vtimezone(input),
            Some("alarm") => alarm_fired(input),
            Some("freebusy") => free_busy(input),
            Some("busy") => busy(input),
            _ => panic!("{case}: no such kind of case"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/ical"),
            "ical",
            |vector: Vector| {
                let answer = answer(&vector.case, vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
