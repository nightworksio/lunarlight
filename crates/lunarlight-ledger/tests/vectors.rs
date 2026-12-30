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
//! # Where the cases come from
//!
//! Every expected answer was worked out by listing the instants each
//! schedule fires at by hand, apart from the crate, and a zone's from
//! `vectors/schedule/fires/`.

#[cfg(test)]
mod runner {
    use jiff::Timestamp;
    use jiff::tz::TimeZone;
    use lunarlight_ledger::{Ledger, Taken, due};
    use lunarlight_schedule::{Cron, Interval, Schedule, When};
    use lunarlight_store_sqlite::Sqlite;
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

    fn instant(text: &str) -> Timestamp {
        text.parse().unwrap()
    }

    fn dued(input: Json) -> Json {
        let case: Due = serde_json::from_value(input).unwrap();
        let when = when(case.cron.as_deref(), case.zone.as_deref(), case.minutes);
        let due = due(&when, case.ran_to, instant(&case.now));
        json!({ "ok": due.map(|at| at.to_string()) })
    }

    async fn taken(input: Json) -> Json {
        let case: Takes = serde_json::from_value(input).unwrap();
        let when = when(case.cron.as_deref(), case.zone.as_deref(), case.minutes);
        let ledger = Ledger::new(Sqlite::in_memory().unwrap());
        ledger.lay_out().await.unwrap();
        let mut answers = Vec::new();
        for now in &case.at {
            let entries = ledger.read().await.unwrap();
            let taken = ledger.take(&entries, "job", &when, instant(now)).await;
            answers.push(match taken.unwrap() {
                Taken::Run(due) => json!({ "taken": "run", "due": due.to_string() }),
                other => json!({ "taken": other.kind() }),
            });
        }
        json!({ "ok": answers })
    }

    /// What `takes` comes to, on a runtime of its own: the database answers
    /// each transaction on one of its blocking threads.
    fn taken_now(input: Json) -> Json {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(taken(input))
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/ledger"),
            "ledger",
            |vector: Vector| {
                let answer = match vector.case.split('/').next() {
                    Some("due") => dued(vector.input),
                    Some("takes") => taken_now(vector.input),
                    _ => panic!("{}: no such kind of case", vector.case),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
