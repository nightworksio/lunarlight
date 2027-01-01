//! The `expand/`, `alarm/` and `busy/` cases: a calendar's times, alarms
//! and busy periods over a window.

use jiff::tz::TimeZone;
use lunarlight_ical::{BusyPeriod, Calendar, Error, Firing, Limits, Occurrence, Window};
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
    #[serde(default)]
    strict: bool,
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

/// `answer`, with why each event that is passed over cannot be read, where
/// any cannot.
fn with_unread(mut answer: Json, unread: &[Error]) -> Json {
    if !unread.is_empty() {
        answer["unread"] = unread.iter().copied().map(refused).collect();
    }
    json!({ "ok": answer })
}

pub(crate) fn expand(input: Json) -> Json {
    let input: Expand = serde_json::from_value(input).unwrap();
    let (window, calendar) = asked(&input);
    let answer = calendar.and_then(|calendar| {
        let expansion = calendar.occurrences(&window, known(&input.zones));
        if input.strict {
            return expansion.strict();
        }
        Ok(expansion)
    });
    match answer {
        Ok(expansion) if input.tally => {
            let found = expansion.occurrences();
            let answer = json!({
                "count": found.len(),
                "first": occurrence_json(found.first().unwrap()),
                "last": occurrence_json(found.last().unwrap()),
                "cut_short": expansion.cut_short(),
            });
            with_unread(answer, expansion.unread())
        }
        Ok(expansion) => {
            let found = expansion.occurrences().iter();
            let answer = json!({
                "occurrences": found.map(occurrence_json).collect::<Vec<_>>(),
                "cut_short": expansion.cut_short(),
            });
            with_unread(answer, expansion.unread())
        }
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
    let answer = calendar.and_then(|calendar| {
        let alarms = calendar.alarms(&window, known(&input.zones));
        if input.strict {
            return alarms.strict();
        }
        Ok(alarms)
    });
    match answer {
        Ok(alarms) if input.tally => {
            let fired = alarms.fired();
            let answer = json!({
                "count": fired.len(),
                "first": firing_json(fired.first().unwrap()),
                "last": firing_json(fired.last().unwrap()),
                "cut_short": alarms.cut_short(),
            });
            with_unread(answer, alarms.unread())
        }
        Ok(alarms) => {
            let answer = json!({
                "fired": alarms.fired().iter().map(firing_json).collect::<Vec<_>>(),
                "cut_short": alarms.cut_short(),
            });
            with_unread(answer, alarms.unread())
        }
        Err(error) => refused(error),
    }
}

pub(crate) fn busy(input: Json) -> Json {
    let input: Expand = serde_json::from_value(input).unwrap();
    assert!(!input.tally, "a busy case lists its periods");
    let (window, calendar) = asked(&input);
    let busy = match calendar {
        Ok(calendar) => calendar.busy(&window, known(&input.zones)),
        Err(error) => return refused(error),
    };
    let listed = |periods: &[BusyPeriod]| periods.iter().map(period_json).collect::<Vec<_>>();
    if input.strict {
        return match busy.periods() {
            Ok(periods) => json!({ "ok": {
                "periods": listed(periods),
                "cut_short": busy.cut_short(),
            }}),
            Err(error) => refused(error),
        };
    }
    let answer = json!({
        "periods": listed(busy.at_least()),
        "cut_short": busy.cut_short(),
    });
    with_unread(answer, busy.unread())
}
