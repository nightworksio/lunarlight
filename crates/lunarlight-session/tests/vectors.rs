//! The shared vectors of `vectors/session/`, run through this crate.
//!
//! What each kind of case holds and expects is written in
//! `vectors/session/README.md`. Every id and key a case expects was worked
//! out by Python's `base64` and `hashlib` from the drawn bytes, and every
//! standing and every decision of the cross-site check is written as the
//! README's rules say, so no case expects what this crate made itself.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use lunarlight_clock::whole_second;
    use lunarlight_secret::Secret;
    use lunarlight_session::{Carried, CrossSite, Error, Form, Limits, SessionId, SessionKey};
    use lunarlight_testkit::FakeRandom;
    use lunarlight_testkit::vectors::{self, Vector};
    use serde_json::{Value, json};

    fn text(value: &Value) -> &str {
        value.as_str().unwrap()
    }

    /// The whole second the instant `value` writes is in, as a session's times
    /// are kept.
    fn second(value: &Value) -> i64 {
        whole_second(text(value).parse().unwrap())
    }

    fn id(input: &Value) -> Result<Value, Error> {
        let drawn = vectors::unhex(text(&input["drawn"])).unwrap();
        let id = SessionId::draw(&FakeRandom::of(drawn))?;
        Ok(json!({ "id": id.expose(), "key": id.key().to_string() }))
    }

    fn key(input: &Value) -> Result<Value, Error> {
        let key = match input.get("presented") {
            Some(presented) => SessionKey::of(text(presented)),
            None => SessionKey::read(text(&input["written"]))?,
        };
        Ok(json!({ "key": key.to_string() }))
    }

    fn standing(input: &Value) -> Value {
        let mut limits = Limits::new();
        if let Some(idle) = input.get("idle") {
            limits = limits.idle(Duration::from_secs(idle.as_u64().unwrap()));
        }
        if let Some(absolute) = input.get("absolute") {
            limits = limits.absolute(Duration::from_secs(absolute.as_u64().unwrap()));
        }
        let (created, seen, now) = (
            second(&input["created"]),
            second(&input["seen"]),
            second(&input["now"]),
        );
        // Past what a double holds apart, the README writes it tagged.
        let left = limits.left(created, now).as_secs();
        let left = if left < 1 << 53 {
            json!(left)
        } else {
            json!({ "$integer": left.to_string() })
        };
        json!({
            "standing": limits.standing(created, seen, now).name(),
            "left": left,
        })
    }

    /// What a request carries of a header a vector writes as `null`, a
    /// string or a list of strings.
    fn carried(value: &Value) -> Carried<'_> {
        match value {
            Value::Null => Carried::Absent,
            Value::Array(values) => Carried::of(values.iter().map(text)),
            one => Carried::One(text(one)),
        }
    }

    fn site(input: &Value) -> Result<Value, Error> {
        let origins = input["origins"].as_array().unwrap().iter().map(text);
        let site = CrossSite::new(origins)?;
        let expected = input
            .get("form")
            .map(|form| Secret::new(text(&form["expected"]).to_owned()));
        let form = expected
            .as_ref()
            .map(|expected| Form::new(expected, input["form"]["presented"].as_str()));
        let sent = site.check(
            text(&input["method"]),
            carried(&input["site"]),
            carried(&input["origin"]),
            form,
        )?;
        Ok(json!({ "sent": sent.name() }))
    }

    fn answer(path: &str, input: &Value) -> Value {
        let answer = match path.split('/').next().unwrap() {
            "id" => id(input),
            "key" => key(input),
            "standing" => Ok(standing(input)),
            "site" => site(input),
            other => panic!("{other} is no kind of case of session"),
        };
        match answer {
            Ok(answer) => json!({ "ok": answer }),
            Err(error) => json!({ "error": error.kind() }),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/session"),
            "session",
            |vector: Vector| (vector.expect, answer(&vector.case, &vector.input)),
        )
        .unwrap();
    }
}
