//! The `write/`, `rule/` and `vtimezone/` cases: a calendar built from what
//! the vectors write, and written.

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use lunarlight_ical::{
    Action, Alarm, BusyPeriod, BusyType, Calendar, Component, Duration, Event, FreeBusy, Period,
    Property, Range, Rdate, Related, Rule, Status, Transparency, Trigger, When, time_zone,
};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::refused;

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

pub(crate) fn write(input: Json) -> Json {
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
pub(crate) fn known(names: &[String]) -> impl Fn(&str) -> Option<TimeZone> + '_ {
    |name: &str| {
        names
            .iter()
            .any(|known| known == name)
            .then(|| TimeZone::get(name).unwrap())
    }
}

pub(crate) fn rule(input: Json) -> Json {
    let input: Ruled = serde_json::from_value(input).unwrap();
    match Rule::parse(&input.text) {
        Ok(rule) => json!({ "ok": rule.to_string() }),
        Err(error) => refused(error),
    }
}

pub(crate) fn vtimezone(input: Json) -> Json {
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
