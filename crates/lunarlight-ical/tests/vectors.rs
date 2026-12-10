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
//!   `summary`, `description`, `extra` and `components`.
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
//!   "first", "last", "cut_short" } }` instead.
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
//!   with `"tally": true` as for `expand/`.
//! - `busy/…`: `input` is as for `expand/`, and `expect` is
//!   `{ "ok": { "periods", "cut_short" } }`, each period as `freebusy/`
//!   writes one.
//! - `vtimezone/…`: `input` is `{ "zone", "years" }`, a zone of the IANA
//!   database and the first and last year, and `expect` is `{ "ok": <a
//!   calendar of the product -//Example//Test//EN holding the zone's
//!   VTIMEZONE> }`.
//!
//! An error is its kind, with the line it is on where it is on one:
//! `{ "error": "syntax", "line": 3 }`. The kinds are `too_large`,
//! `line_too_long`, `too_many_components`, `too_many_properties`,
//! `too_many_params`, `too_deep`, `not_text`, `syntax`, `unclosed`,
//! `mismatched`, `outside`, `empty`, `not_calendar`, `value`,
//! `end_and_duration` and `zone` for a file read, and `year`, `name`,
//! `control` and `zone` for a calendar written.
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
mod runner {
    use jiff::Timestamp;
    use jiff::civil::{Date, DateTime};
    use jiff::tz::TimeZone;
    use lunarlight_ical::{
        Action, Alarm, BusyPeriod, BusyType, Calendar, Component, Duration, Error, Event, Firing,
        FreeBusy, Limits, Period, Property, Range, Rdate, Related, Rule, Status, Transparency,
        Trigger, When, Window, escaped, fold, time_zone, unescaped,
    };
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Map, Value as Json, json};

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

    #[derive(Deserialize, Default)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        bytes: Option<usize>,
        line_bytes: Option<usize>,
        components: Option<usize>,
        properties: Option<usize>,
        params: Option<usize>,
        depth: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct File {
        text: Option<String>,
        base64: Option<String>,
        #[serde(default)]
        limits: Bounds,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Param {
        name: String,
        values: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Written {
        name: String,
        #[serde(default)]
        params: Vec<Param>,
        text: Option<String>,
        texts: Option<Vec<String>>,
        raw: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Part {
        name: String,
        #[serde(default)]
        properties: Vec<Written>,
        #[serde(default)]
        components: Vec<Part>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Time {
        date: Option<String>,
        floating: Option<String>,
        utc: Option<String>,
        zoned: Option<String>,
        zone: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Happening {
        uid: String,
        stamp: String,
        sequence: Option<u32>,
        start: Option<Time>,
        end: Option<Time>,
        duration: Option<String>,
        summary: Option<String>,
        description: Option<String>,
        location: Option<String>,
        url: Option<String>,
        status: Option<String>,
        transparency: Option<String>,
        #[serde(default)]
        rules: Vec<String>,
        #[serde(default)]
        rdates: Vec<Added>,
        #[serde(default)]
        exdates: Vec<Time>,
        recurrence_id: Option<Time>,
        range: Option<String>,
        #[serde(default)]
        extra: Vec<Written>,
        #[serde(default)]
        alarms: Vec<Alarmed>,
        #[serde(default)]
        components: Vec<Part>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Alarmed {
        action: String,
        trigger: Triggered,
        repeat: Option<u32>,
        duration: Option<String>,
        summary: Option<String>,
        description: Option<String>,
        #[serde(default)]
        extra: Vec<Written>,
        #[serde(default)]
        components: Vec<Part>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Triggered {
        offset: Option<String>,
        related: Option<String>,
        at: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answered {
        uid: String,
        stamp: String,
        start: Option<String>,
        end: Option<String>,
        #[serde(default)]
        periods: Vec<Stretched>,
        #[serde(default)]
        extra: Vec<Written>,
        #[serde(default)]
        components: Vec<Part>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Stretched {
        r#type: String,
        from: String,
        until: String,
    }

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Added {
        During { period: Stretch },
        At(Time),
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Stretch {
        start: Time,
        end: Option<Time>,
        duration: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Ruled {
        text: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Expand {
        text: String,
        zones: Vec<String>,
        from: String,
        until: String,
        floating: Option<String>,
        #[serde(default)]
        tally: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Zoned {
        zone: String,
        years: [i16; 2],
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Write {
        zones: Option<Vec<String>>,
        product: String,
        #[serde(default)]
        properties: Vec<Written>,
        #[serde(default)]
        events: Vec<Happening>,
        #[serde(default)]
        free_busy: Vec<Answered>,
        #[serde(default)]
        components: Vec<Part>,
    }

    /// A refusal as a vector expects it: its kind, and its line where it
    /// is on one.
    fn refused(error: Error) -> Json {
        match error.line() {
            Some(line) => json!({ "error": error.kind(), "line": line }),
            None => json!({ "error": error.kind() }),
        }
    }

    /// The bytes of a file, from its text or its base64.
    fn bytes(file: &File) -> Vec<u8> {
        match (&file.text, &file.base64) {
            (Some(text), None) => text.as_bytes().to_vec(),
            (None, Some(base64)) => decode(base64),
            _ => panic!("a file is a text or base64, one of them"),
        }
    }

    /// The bytes standard base64 with padding writes.
    fn decode(text: &str) -> Vec<u8> {
        const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        let mut bits = 0_u32;
        let mut held = 0;
        let mut out = Vec::new();
        for byte in text.bytes().filter(|byte| *byte != b'=') {
            let value = ALPHABET.iter().position(|each| *each == byte).unwrap();
            bits = (bits << 6) | u32::try_from(value).unwrap();
            held += 6;
            if held >= 8 {
                held -= 8;
                out.push(u8::try_from((bits >> held) & 0xFF).unwrap());
            }
        }
        out
    }

    fn limits(bounds: &Bounds) -> Limits {
        let mut limits = Limits::new();
        if let Some(bytes) = bounds.bytes {
            limits = limits.bytes(bytes);
        }
        if let Some(bytes) = bounds.line_bytes {
            limits = limits.line_bytes(bytes);
        }
        if let Some(components) = bounds.components {
            limits = limits.components(components);
        }
        if let Some(properties) = bounds.properties {
            limits = limits.properties(properties);
        }
        if let Some(params) = bounds.params {
            limits = limits.params(params);
        }
        if let Some(depth) = bounds.depth {
            limits = limits.depth(depth);
        }
        limits
    }

    fn property_json(property: &Property) -> Json {
        let mut answer = Map::new();
        answer.insert("name".to_owned(), json!(property.name()));
        if !property.params().is_empty() {
            let params: Vec<Json> = property
                .params()
                .iter()
                .map(|param| json!({ "name": param.name(), "values": param.values() }))
                .collect();
            answer.insert("params".to_owned(), json!(params));
        }
        answer.insert("value".to_owned(), json!(property.value()));
        Json::Object(answer)
    }

    fn component_json(component: &Component) -> Json {
        json!({
            "name": component.name(),
            "properties": component.properties().iter().map(property_json).collect::<Vec<_>>(),
            "components": component.components().iter().map(component_json).collect::<Vec<_>>(),
        })
    }

    fn time_json(when: &When) -> Json {
        match when {
            When::Date(day) => json!({ "date": day.to_string() }),
            When::Floating(wall) => json!({ "floating": wall.to_string() }),
            When::Utc(moment) => json!({ "utc": moment.to_string() }),
            When::Zoned { wall, zone } => json!({ "zoned": wall.to_string(), "zone": zone }),
        }
    }

    fn rdate_json(rdate: &Rdate) -> Json {
        match rdate {
            Rdate::At(when) => time_json(when),
            Rdate::During(period) => {
                let mut stretch = Map::new();
                stretch.insert("start".to_owned(), time_json(period.start()));
                if let Some(end) = period.end() {
                    stretch.insert("end".to_owned(), time_json(end));
                }
                if let Some(duration) = period.duration() {
                    stretch.insert("duration".to_owned(), json!(duration.to_string()));
                }
                json!({ "period": stretch })
            }
        }
    }

    fn event_json(event: &Event) -> Json {
        let mut answer = Map::new();
        let mut put = |key: &str, value: Option<Json>| {
            if let Some(value) = value {
                answer.insert(key.to_owned(), value);
            }
        };
        put("uid", event.uid().map(|uid| json!(uid)));
        put("stamp", event.stamp().map(|stamp| json!(stamp.to_string())));
        put("sequence", event.sequence().map(|sequence| json!(sequence)));
        put("start", event.start().map(time_json));
        put("end", event.end().map(time_json));
        put(
            "duration",
            event.duration().map(|duration| json!(duration.to_string())),
        );
        put("summary", event.summary().map(|text| json!(text)));
        put("description", event.description().map(|text| json!(text)));
        put("location", event.location().map(|text| json!(text)));
        put("url", event.url().map(|url| json!(url)));
        put(
            "status",
            event
                .status()
                .map(|status| json!(status.word().to_lowercase())),
        );
        put(
            "transparency",
            event
                .transparency()
                .map(|transparency| json!(transparency.word().to_lowercase())),
        );
        put(
            "rules",
            (!event.rules().is_empty()).then(|| {
                json!(
                    event
                        .rules()
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                )
            }),
        );
        put(
            "rdates",
            (!event.rdates().is_empty())
                .then(|| json!(event.rdates().iter().map(rdate_json).collect::<Vec<_>>())),
        );
        put(
            "exdates",
            (!event.exdates().is_empty())
                .then(|| json!(event.exdates().iter().map(time_json).collect::<Vec<_>>())),
        );
        if let Some((id, range)) = event.recurrence_id() {
            put("recurrence_id", Some(time_json(id)));
            if range == Range::ThisAndFuture {
                put("range", Some(json!("this_and_future")));
            }
        }
        put(
            "extra",
            (!event.extra().is_empty())
                .then(|| json!(event.extra().iter().map(property_json).collect::<Vec<_>>())),
        );
        put(
            "alarms",
            (!event.alarms().is_empty())
                .then(|| json!(event.alarms().iter().map(alarm_json).collect::<Vec<_>>())),
        );
        put(
            "components",
            (!event.components().is_empty()).then(|| {
                json!(
                    event
                        .components()
                        .iter()
                        .map(component_json)
                        .collect::<Vec<_>>()
                )
            }),
        );
        Json::Object(answer)
    }

    fn alarm_json(alarm: &Alarm) -> Json {
        let mut answer = Map::new();
        answer.insert(
            "action".to_owned(),
            json!(alarm.action().word().to_ascii_lowercase()),
        );
        let trigger = match alarm.trigger() {
            Trigger::Relative {
                offset,
                related: Related::Start,
            } => json!({ "offset": offset.to_string() }),
            Trigger::Relative {
                offset,
                related: Related::End,
            } => json!({ "offset": offset.to_string(), "related": "end" }),
            Trigger::At(at) => json!({ "at": at.to_string() }),
        };
        answer.insert("trigger".to_owned(), trigger);
        if let Some((count, every)) = alarm.repeat() {
            answer.insert("repeat".to_owned(), json!(count));
            answer.insert("duration".to_owned(), json!(every.to_string()));
        }
        if let Some(text) = alarm.summary() {
            answer.insert("summary".to_owned(), json!(text));
        }
        if let Some(text) = alarm.description() {
            answer.insert("description".to_owned(), json!(text));
        }
        if !alarm.extra().is_empty() {
            let extra: Vec<Json> = alarm.extra().iter().map(property_json).collect();
            answer.insert("extra".to_owned(), json!(extra));
        }
        if !alarm.components().is_empty() {
            let held: Vec<Json> = alarm.components().iter().map(component_json).collect();
            answer.insert("components".to_owned(), json!(held));
        }
        Json::Object(answer)
    }

    fn period_json(period: &BusyPeriod) -> Json {
        json!({
            "type": period.kind().word().to_ascii_lowercase(),
            "from": period.from().to_string(),
            "until": period.until().to_string(),
        })
    }

    fn free_busy_json(answer: &FreeBusy) -> Json {
        let mut out = Map::new();
        let mut put = |key: &str, value: Option<Json>| {
            if let Some(value) = value {
                out.insert(key.to_owned(), value);
            }
        };
        put("uid", answer.uid().map(|uid| json!(uid)));
        for (key, at) in [
            ("stamp", answer.stamp()),
            ("start", answer.start()),
            ("end", answer.end()),
        ] {
            put(key, at.map(|at| json!(at.to_string())));
        }
        put(
            "periods",
            (!answer.periods().is_empty())
                .then(|| json!(answer.periods().iter().map(period_json).collect::<Vec<_>>())),
        );
        put(
            "extra",
            (!answer.extra().is_empty())
                .then(|| json!(answer.extra().iter().map(property_json).collect::<Vec<_>>())),
        );
        put(
            "components",
            (!answer.components().is_empty()).then(|| {
                json!(
                    answer
                        .components()
                        .iter()
                        .map(component_json)
                        .collect::<Vec<_>>()
                )
            }),
        );
        Json::Object(out)
    }

    fn time(time: &Time) -> When {
        match time {
            Time {
                date: Some(day),
                floating: None,
                utc: None,
                zoned: None,
                zone: None,
            } => When::Date(day.parse::<Date>().unwrap()),
            Time {
                date: None,
                floating: Some(wall),
                utc: None,
                zoned: None,
                zone: None,
            } => When::Floating(wall.parse::<DateTime>().unwrap()),
            Time {
                date: None,
                floating: None,
                utc: Some(moment),
                zoned: None,
                zone: None,
            } => When::Utc(moment.parse::<Timestamp>().unwrap()),
            Time {
                date: None,
                floating: None,
                utc: None,
                zoned: Some(wall),
                zone: Some(zone),
            } => When::Zoned {
                wall: wall.parse::<DateTime>().unwrap(),
                zone: zone.clone(),
            },
            _ => panic!("a time is in one of its four forms"),
        }
    }

    fn property(written: &Written) -> Property {
        let made = match (&written.text, &written.texts, &written.raw) {
            (Some(text), None, None) => Property::text(&written.name, text),
            (None, Some(texts), None) => {
                Property::texts(&written.name, texts.iter().map(String::as_str))
            }
            (None, None, Some(raw)) => Property::raw(&written.name, raw),
            _ => panic!("a property to write has one of text, texts and raw"),
        };
        written.params.iter().fold(made, |made, param| {
            made.with_param(&param.name, param.values.iter().map(String::as_str))
        })
    }

    fn component(part: &Part) -> Component {
        let made = part
            .properties
            .iter()
            .fold(Component::new(&part.name), |made, written| {
                made.with_property(property(written))
            });
        part.components
            .iter()
            .fold(made, |made, inner| made.with_component(component(inner)))
    }

    fn event(happening: &Happening) -> Event {
        let mut made = Event::new(&happening.uid, happening.stamp.parse().unwrap());
        if let Some(sequence) = happening.sequence {
            made = made.with_sequence(sequence);
        }
        if let Some(start) = &happening.start {
            made = made.with_start(time(start));
        }
        if let Some(end) = &happening.end {
            made = made.with_end(time(end));
        }
        if let Some(duration) = &happening.duration {
            made = made.with_duration(Duration::parse(duration).unwrap());
        }
        if let Some(text) = &happening.summary {
            made = made.with_summary(text);
        }
        if let Some(text) = &happening.description {
            made = made.with_description(text);
        }
        if let Some(text) = &happening.location {
            made = made.with_location(text);
        }
        if let Some(url) = &happening.url {
            made = made.with_url(url);
        }
        if let Some(status) = &happening.status {
            let status = Status::ALL
                .into_iter()
                .find(|each| each.word().eq_ignore_ascii_case(status))
                .unwrap();
            made = made.with_status(status);
        }
        if let Some(transparency) = &happening.transparency {
            let transparency = Transparency::ALL
                .into_iter()
                .find(|each| each.word().eq_ignore_ascii_case(transparency))
                .unwrap();
            made = made.with_transparency(transparency);
        }
        for rule in &happening.rules {
            made = made.with_rule(Rule::parse(rule).unwrap());
        }
        for added in &happening.rdates {
            made = made.with_rdate(match added {
                Added::At(at) => Rdate::At(time(at)),
                Added::During { period } => Rdate::During(match (&period.end, &period.duration) {
                    (Some(end), None) => Period::ending(time(&period.start), time(end)),
                    (None, Some(duration)) => {
                        Period::lasting(time(&period.start), Duration::parse(duration).unwrap())
                    }
                    _ => panic!("a period has one of end and duration"),
                }),
            });
        }
        for exdate in &happening.exdates {
            made = made.with_exdate(time(exdate));
        }
        if let Some(id) = &happening.recurrence_id {
            let range = match happening.range.as_deref() {
                None => Range::This,
                Some("this_and_future") => Range::ThisAndFuture,
                Some(other) => panic!("{other}: no such range"),
            };
            made = made.with_recurrence_id(time(id), range);
        }
        let made = happening
            .extra
            .iter()
            .fold(made, |made, written| made.with_property(property(written)));
        let made = happening
            .alarms
            .iter()
            .fold(made, |made, alarmed| made.with_alarm(alarm(alarmed)));
        happening
            .components
            .iter()
            .fold(made, |made, part| made.with_component(component(part)))
    }

    fn alarm(alarmed: &Alarmed) -> Alarm {
        let trigger = match &alarmed.trigger {
            Triggered {
                offset: Some(offset),
                related,
                at: None,
            } => Trigger::Relative {
                offset: Duration::parse(offset).unwrap(),
                related: match related.as_deref() {
                    None => Related::Start,
                    Some("end") => Related::End,
                    Some(other) => panic!("{other}: no such end"),
                },
            },
            Triggered {
                offset: None,
                related: None,
                at: Some(at),
            } => Trigger::At(at.parse().unwrap()),
            _ => panic!("a trigger is an offset or an instant"),
        };
        let mut made = Alarm::new(Action::from_word(&alarmed.action), trigger);
        match (alarmed.repeat, &alarmed.duration) {
            (Some(count), Some(every)) => {
                made = made.with_repeat(count, Duration::parse(every).unwrap());
            }
            (None, None) => {}
            _ => panic!("an alarm repeats with a count and a length, or not"),
        }
        if let Some(text) = &alarmed.summary {
            made = made.with_summary(text);
        }
        if let Some(text) = &alarmed.description {
            made = made.with_description(text);
        }
        let made = alarmed
            .extra
            .iter()
            .fold(made, |made, written| made.with_property(property(written)));
        alarmed
            .components
            .iter()
            .fold(made, |made, part| made.with_component(component(part)))
    }

    fn answered(answered: &Answered) -> FreeBusy {
        let mut made = FreeBusy::new(&answered.uid, answered.stamp.parse().unwrap());
        if let Some(start) = &answered.start {
            made = made.with_start(start.parse().unwrap());
        }
        if let Some(end) = &answered.end {
            made = made.with_end(end.parse().unwrap());
        }
        for stretched in &answered.periods {
            let kind = BusyType::ALL
                .into_iter()
                .find(|kind| kind.word().eq_ignore_ascii_case(&stretched.r#type))
                .unwrap();
            made = made.with_period(BusyPeriod::new(
                kind,
                stretched.from.parse().unwrap(),
                stretched.until.parse().unwrap(),
            ));
        }
        let made = answered
            .extra
            .iter()
            .fold(made, |made, written| made.with_property(property(written)));
        answered
            .components
            .iter()
            .fold(made, |made, part| made.with_component(component(part)))
    }

    fn read(input: Json) -> Json {
        let file: File = serde_json::from_value(input).unwrap();
        match Calendar::read_all(&bytes(&file), limits(&file.limits)) {
            Ok(calendars) => json!({
                "ok": calendars.iter().map(|calendar| component_json(calendar.component())).collect::<Vec<_>>()
            }),
            Err(error) => refused(error),
        }
    }

    fn events(input: Json) -> Json {
        let file: File = serde_json::from_value(input).unwrap();
        let answer =
            Calendar::read_all(&bytes(&file), limits(&file.limits)).and_then(|calendars| {
                let mut all = Vec::new();
                for calendar in &calendars {
                    all.extend(calendar.events()?.iter().map(event_json));
                }
                Ok(all)
            });
        match answer {
            Ok(all) => json!({ "ok": all }),
            Err(error) => refused(error),
        }
    }

    fn write(input: Json) -> Json {
        let input: Write = serde_json::from_value(input).unwrap();
        let calendar = input
            .properties
            .iter()
            .fold(Calendar::new(&input.product), |calendar, written| {
                calendar.with_property(property(written))
            });
        let written = input
            .events
            .iter()
            .try_fold(calendar, |calendar, happening| {
                calendar.with_event(&event(happening))
            })
            .and_then(|calendar| {
                input.free_busy.iter().try_fold(calendar, |calendar, each| {
                    calendar.with_free_busy(&answered(each))
                })
            })
            .map(|calendar| {
                input.components.iter().fold(calendar, |calendar, part| {
                    calendar.with_component(component(part))
                })
            })
            .and_then(|calendar| match &input.zones {
                Some(names) => calendar.with_time_zones(known(names)),
                None => Ok(calendar),
            })
            .and_then(|calendar| calendar.write());
        match written {
            Ok(text) => json!({ "ok": text }),
            Err(error) => refused(error),
        }
    }

    /// A lookup that knows the zones `names` names, from the database
    /// `jiff` bundles, and no other.
    fn known(names: &[String]) -> impl Fn(&str) -> Option<TimeZone> + '_ {
        |name: &str| {
            names
                .iter()
                .any(|known| known == name)
                .then(|| TimeZone::get(name).unwrap())
        }
    }

    fn rule(input: Json) -> Json {
        let input: Ruled = serde_json::from_value(input).unwrap();
        match Rule::parse(&input.text) {
            Ok(rule) => json!({ "ok": rule.to_string() }),
            Err(error) => refused(error),
        }
    }

    fn occurrence_json(occurrence: &lunarlight_ical::Occurrence) -> Json {
        let mut answer = Map::new();
        answer.insert("start".to_owned(), time_json(occurrence.start()));
        answer.insert("end".to_owned(), time_json(occurrence.end()));
        if let Some(id) = occurrence.recurrence_id() {
            answer.insert("recurrence_id".to_owned(), time_json(id));
        }
        if let Some(summary) = occurrence.event().summary() {
            answer.insert("summary".to_owned(), json!(summary));
        }
        Json::Object(answer)
    }

    fn expand(input: Json) -> Json {
        let input: Expand = serde_json::from_value(input).unwrap();
        let (window, calendar) = asked(&input);
        let answer =
            calendar.and_then(|calendar| calendar.occurrences(&window, known(&input.zones)));
        match answer {
            Ok(expansion) if input.tally => {
                let found = expansion.occurrences();
                json!({ "ok": {
                    "count": found.len(),
                    "first": occurrence_json(found.first().unwrap()),
                    "last": occurrence_json(found.last().unwrap()),
                    "cut_short": expansion.cut_short(),
                }})
            }
            Ok(expansion) => json!({ "ok": {
                "occurrences": expansion.occurrences().iter().map(occurrence_json).collect::<Vec<_>>(),
                "cut_short": expansion.cut_short(),
            }}),
            Err(error) => refused(error),
        }
    }

    /// The window an `expand/`, `alarm/` or `busy/` case asks about, and
    /// the calendar it reads.
    fn asked(input: &Expand) -> (Window, Result<Calendar, Error>) {
        let mut window = Window::new(input.from.parse().unwrap(), input.until.parse().unwrap());
        if let Some(zone) = &input.floating {
            window = window.floating(TimeZone::get(zone).unwrap());
        }
        (window, Calendar::read(input.text.as_bytes(), Limits::new()))
    }

    fn firing_json(firing: &Firing) -> Json {
        let mut answer = Map::new();
        answer.insert("at".to_owned(), json!(firing.at().to_string()));
        answer.insert("alarm".to_owned(), json!(firing.index()));
        answer.insert("repeat".to_owned(), json!(firing.repeat()));
        if let Some(occurrence) = firing.occurrence() {
            answer.insert("start".to_owned(), time_json(occurrence.start()));
        }
        if let Some(summary) = firing.event().summary() {
            answer.insert("summary".to_owned(), json!(summary));
        }
        Json::Object(answer)
    }

    fn alarm_fired(input: Json) -> Json {
        let input: Expand = serde_json::from_value(input).unwrap();
        let (window, calendar) = asked(&input);
        match calendar.and_then(|calendar| calendar.alarms(&window, known(&input.zones))) {
            Ok(alarms) if input.tally => {
                let fired = alarms.fired();
                json!({ "ok": {
                    "count": fired.len(),
                    "first": firing_json(fired.first().unwrap()),
                    "last": firing_json(fired.last().unwrap()),
                    "cut_short": alarms.cut_short(),
                }})
            }
            Ok(alarms) => json!({ "ok": {
                "fired": alarms.fired().iter().map(firing_json).collect::<Vec<_>>(),
                "cut_short": alarms.cut_short(),
            }}),
            Err(error) => refused(error),
        }
    }

    fn busy(input: Json) -> Json {
        let input: Expand = serde_json::from_value(input).unwrap();
        assert!(!input.tally, "a busy case lists its periods");
        let (window, calendar) = asked(&input);
        match calendar.and_then(|calendar| calendar.busy(&window, known(&input.zones))) {
            Ok(busy) => json!({ "ok": {
                "periods": busy.periods().iter().map(period_json).collect::<Vec<_>>(),
                "cut_short": busy.cut_short(),
            }}),
            Err(error) => refused(error),
        }
    }

    fn free_busy(input: Json) -> Json {
        let file: File = serde_json::from_value(input).unwrap();
        let answer =
            Calendar::read_all(&bytes(&file), limits(&file.limits)).and_then(|calendars| {
                let mut all = Vec::new();
                for calendar in &calendars {
                    all.extend(calendar.free_busy()?.iter().map(free_busy_json));
                }
                Ok(all)
            });
        match answer {
            Ok(all) => json!({ "ok": all }),
            Err(error) => refused(error),
        }
    }

    fn vtimezone(input: Json) -> Json {
        let input: Zoned = serde_json::from_value(input).unwrap();
        let zone = TimeZone::get(&input.zone).unwrap();
        let [first, last] = input.years;
        match time_zone(&input.zone, &zone, first..=last) {
            Ok(component) => json!({
                "ok": Calendar::new("-//Example//Test//EN").with_component(component).write().unwrap()
            }),
            Err(error) => refused(error),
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
