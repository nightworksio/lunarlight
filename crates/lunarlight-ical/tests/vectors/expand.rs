//! The `expand/`, `alarm/` and `busy/` cases: a calendar's times, alarms
//! and busy periods over a window.

use jiff::tz::TimeZone;
use lunarlight_ical::{Calendar, Error, Firing, Limits, Occurrence, Window};
use serde::Deserialize;
use serde_json::{Map, Value as Json, json};

use crate::read::{period_json, time_json};
use crate::runner::refused;
use crate::write::known;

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

fn occurrence_json(occurrence: &Occurrence) -> Json {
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

pub(crate) fn expand(input: Json) -> Json {
    let input: Expand = serde_json::from_value(input).unwrap();
    let (window, calendar) = asked(&input);
    let answer = calendar.and_then(|calendar| calendar.occurrences(&window, known(&input.zones)));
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

pub(crate) fn alarm_fired(input: Json) -> Json {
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

pub(crate) fn busy(input: Json) -> Json {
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
