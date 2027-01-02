//! The shared vectors of `vectors/ledger/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A time is RFC 3339 in UTC with `Z`, and a zone is its name in the IANA
//! time zone database. A job's schedule is `{ "cron", "zone" }`, a cron
//! expression read on the zone's wall clock, or `{ "minutes" }`, an
//! interval counted from the Unix epoch, as `vectors/schedule/` reads each.
//!
//! - `due/…`: `input` is the schedule and `{ "ran_to", "now" }`: the
//!   instant the job's schedule was read up to, in milliseconds since the
//!   Unix epoch as the table holds it, and now. `expect` is `{ "ok": … }`,
//!   the last instant the schedule fires at after `ran_to` and no later
//!   than `now`, or `null` where none is.
//! - `takes/…`: `input` is the schedule and `{ "at" }`, the instants one
//!   job is taken at, in turn, over one ledger that starts empty. `expect`
//!   is `{ "ok": [ … ] }`, what each take came to: `{ "taken": "met" }`,
//!   `{ "taken": "not_due" }`, or `{ "taken": "run", "due": … }` with the
//!   instant the run is handed. A take that moves the job's instant moves
//!   it to the instant it was taken at, in milliseconds.
//!
//! - `moments/…`: `input` is `{ "moment", "again", "at" }`: the moment a
//!   job runs at, the seconds after a run until a moment it left where it
//!   was is due again, and the instants the job is taken at, in turn, over
//!   one ledger that starts empty. `expect` is what each take came to, as
//!   in `takes/`, and none is `met`.
//! - `wakes/…`: `input` is `{ "woken", "at" }`: the instants a job is woken
//!   for, all before the first take, and the instants it is taken at, in
//!   turn, by the last wake that has come by each. `expect` is what each take
//!   came to, as in `takes/`: `not_due` where no wake is left that has come,
//!   and none is `met`.
//!
//! # Where the cases come from
//!
//! Every expected answer was worked out by listing the instants each
//! schedule fires at by hand, apart from the crate, and a zone's from
//! `vectors/schedule/fires/`.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::Timestamp;
    use jiff::tz::TimeZone;
    use lunarlight_ledger::{Ledger, Taken, due};
    use lunarlight_schedule::{Cron, Interval, Schedule, When};
    use lunarlight_store_sqlite::SqliteSql;
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// The schedule a case names: a cron expression in a zone, or minutes.
    fn when(cron: Option<&str>, zone: Option<&str>, minutes: Option<u32>) -> When {
        match (cron, zone, minutes) {
            (Some(cron), Some(zone), None) => {
                let zone = TimeZone::get(zone).unwrap();
                Schedule::new(Cron::parse(cron).unwrap(), zone).into()
            }
            (None, None, Some(minutes)) => Interval::minutes(minutes).unwrap().into(),
            _ => panic!("a job is a cron expression in a zone, or minutes"),
        }
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Due {
        cron: Option<String>,
        zone: Option<String>,
        minutes: Option<u32>,
        ran_to: i64,
        now: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Takes {
        cron: Option<String>,
        zone: Option<String>,
        minutes: Option<u32>,
        at: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Moments {
        moment: String,
        again: u64,
        at: Vec<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Woken {
        woken: Vec<String>,
        at: Vec<String>,
    }

    fn instant(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn dued(input: Json) -> Json {
        let case: Due = serde_json::from_value(input).unwrap();
        let when = when(case.cron.as_deref(), case.zone.as_deref(), case.minutes);
        let due = due(&when, case.ran_to, instant(&case.now));
        json!({ "ok": due.map(|at| at.to_string()) })
    }

    /// What a take came to, as a vector writes it.
    fn came_to(taken: Taken) -> Json {
        match taken {
            Taken::Run(due) => json!({ "taken": "run", "due": due.to_string() }),
            other => json!({ "taken": other.kind() }),
        }
    }

    async fn taken(input: Json) -> Json {
        let case: Takes = serde_json::from_value(input).unwrap();
        let when = when(case.cron.as_deref(), case.zone.as_deref(), case.minutes);
        let ledger = Ledger::new(SqliteSql::in_memory().unwrap());
        ledger.lay_out().await.unwrap();
        let mut answers = Vec::new();
        for now in &case.at {
            let entries = ledger.read().await.unwrap();
            let taken = ledger.take(&entries, "job", &when, instant(now)).await;
            answers.push(came_to(taken.unwrap()));
        }
        json!({ "ok": answers })
    }

    async fn moments(input: Json) -> Json {
        let case: Moments = serde_json::from_value(input).unwrap();
        let (moment, again) = (instant(&case.moment), Duration::from_secs(case.again));
        let ledger = Ledger::new(SqliteSql::in_memory().unwrap());
        ledger.lay_out().await.unwrap();
        let mut answers = Vec::new();
        for now in &case.at {
            let entries = ledger.read().await.unwrap();
            let taken = ledger.take_moment(&entries, "job", moment, again, instant(now));
            answers.push(came_to(taken.await.unwrap()));
        }
        json!({ "ok": answers })
    }

    async fn woken(input: Json) -> Json {
        let case: Woken = serde_json::from_value(input).unwrap();
        let ledger = Ledger::new(SqliteSql::in_memory().unwrap());
        ledger.lay_out().await.unwrap();
        for at in &case.woken {
            ledger.wake("job", instant(at)).await.unwrap();
        }
        let mut answers = Vec::new();
        for now in case.at.iter().map(|now| instant(now)) {
            let taken = match ledger.wakes(now).await.unwrap().due("job", now) {
                Some(at) => ledger.take_wake("job", at, now).await.unwrap(),
                None => Taken::NotDue,
            };
            answers.push(came_to(taken));
        }
        json!({ "ok": answers })
    }

    /// What `takes` comes to, on a runtime of its own: the database answers
    /// each transaction on one of its blocking threads.
    fn now(takes: impl Future<Output = Json>) -> Json {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(takes)
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/ledger"),
            "ledger",
            |vector: Vector| {
                let answer = match vector.case.split('/').next() {
                    Some("due") => dued(vector.input),
                    Some("moments") => now(moments(vector.input)),
                    Some("takes") => now(taken(vector.input)),
                    Some("wakes") => now(woken(vector.input)),
                    _ => panic!("{}: no such kind of case", vector.case),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
