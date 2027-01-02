//! The `read/`, `events/` and `freebusy/` cases: a file read, and what it
//! holds written as the vectors write it.

use lunarlight_ical::{
    Alarm, BusyPeriod, Calendar, Component, Event, FreeBusy, Limits, Property, Range, Rdate,
    Related, Trigger, When,
};
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

use crate::runner::refused;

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
    #[serde(default)]
    strict: bool,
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

pub(crate) fn time_json(when: &When) -> Json {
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

pub(crate) fn period_json(period: &BusyPeriod) -> Json {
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

pub(crate) fn read(input: Json) -> Json {
    let file: File = serde_json::from_value(input).unwrap();
    match Calendar::read_all(&bytes(&file), limits(&file.limits)) {
        Ok(calendars) => json!({
            "ok": calendars.iter().map(|calendar| component_json(calendar.component())).collect::<Vec<_>>()
        }),
        Err(error) => refused(error),
    }
}

pub(crate) fn events(input: Json) -> Json {
    let file: File = serde_json::from_value(input).unwrap();
    let read = Calendar::read_all(&bytes(&file), limits(&file.limits)).and_then(|calendars| {
        let (mut all, mut unread) = (Vec::new(), Vec::new());
        for events in calendars.iter().map(Calendar::events) {
            unread.extend(events.unread().iter().copied().map(refused));
            all.extend(events.events().iter().map(event_json));
            if file.strict {
                events.strict()?;
            }
        }
        Ok((all, unread))
    });
    match read {
        Ok((all, unread)) if unread.is_empty() => json!({ "ok": all }),
        Ok((all, unread)) => json!({ "ok": { "events": all, "unread": unread } }),
        Err(error) => refused(error),
    }
}

pub(crate) fn free_busy(input: Json) -> Json {
    let file: File = serde_json::from_value(input).unwrap();
    let answer = Calendar::read_all(&bytes(&file), limits(&file.limits)).and_then(|calendars| {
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
