//! The shared vectors of `vectors/settings/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `input` is `{ "set", "ask" }`. `set` is an object of the names that are
//! set, each with its text. `ask` lists the settings asked for, in order,
//! each `{ "name", "as" }`, the type it is read as: `text`, `secret`,
//! `path`, `bool`, `u8`, `u16`, `u32`, `u64`, `usize`, `i32`, `i64`, `ip`,
//! `ipv4`, `ipv6` or `address`. It is needed, unless it has `optional`,
//! `true`, or `or`, the text of its default. Where `input` has `given`,
//! `true`, the reader is told the names that are set.
//!
//! `expect` is `{ "ok": { "settings" } }`, each name with its value as text,
//! a secret's as it is shown, and `null` for one that is optional and is
//! not set; or `{ "ok": { "faults", "says" } }`, each fault `{ "name",
//! "kind" }`, with `expects` where it is wrong and `near` where it names
//! another, and the whole error's message. Either has `misspelt` where
//! there are any, each `[asked, given]`.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;
    use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
    use std::path::PathBuf;

    use lunarlight_secret::{EnvSecrets, Secret};
    use lunarlight_settings::{Fault, Reader, Setting};
    use lunarlight_testkit::answered;
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Map, Value, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        set: BTreeMap<String, String>,
        ask: Vec<Ask>,
        #[serde(default)]
        given: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Ask {
        name: String,
        r#as: String,
        #[serde(default)]
        optional: bool,
        or: Option<String>,
    }

    /// What `from` answers for `ask`, as `T` and shown by `show`.
    fn read<T: Setting>(
        from: &mut Reader<'_, EnvSecrets>,
        ask: &Ask,
        show: fn(&T) -> String,
    ) -> Result<Value, Fault> {
        let name = ask.name.as_str();
        if ask.optional {
            let found = answered(from.optional::<T>(name)).unwrap()?;
            return Ok(found.as_ref().map(show).into());
        }
        let found = match &ask.or {
            Some(default) => {
                let default = T::read(Secret::named(name, default.as_str())).unwrap();
                answered(from.or(name, default)).unwrap()?
            }
            None => answered(from.needed::<T>(name)).unwrap()?,
        };
        Ok(show(&found).into())
    }

    fn typed(from: &mut Reader<'_, EnvSecrets>, ask: &Ask) -> Result<Value, Fault> {
        match ask.r#as.as_str() {
            "text" => read::<String>(from, ask, String::clone),
            "secret" => read::<Secret<String>>(from, ask, ToString::to_string),
            "path" => read::<PathBuf>(from, ask, |path| path.display().to_string()),
            "bool" => read::<bool>(from, ask, ToString::to_string),
            "u8" => read::<u8>(from, ask, ToString::to_string),
            "u16" => read::<u16>(from, ask, ToString::to_string),
            "u32" => read::<u32>(from, ask, ToString::to_string),
            "u64" => read::<u64>(from, ask, ToString::to_string),
            "usize" => read::<usize>(from, ask, ToString::to_string),
            "i32" => read::<i32>(from, ask, ToString::to_string),
            "i64" => read::<i64>(from, ask, ToString::to_string),
            "ip" => read::<IpAddr>(from, ask, ToString::to_string),
            "ipv4" => read::<Ipv4Addr>(from, ask, ToString::to_string),
            "ipv6" => read::<Ipv6Addr>(from, ask, ToString::to_string),
            "address" => read::<SocketAddr>(from, ask, ToString::to_string),
            other => panic!("no type {other}"),
        }
    }

    fn told(fault: &Fault) -> Value {
        let mut told = json!({ "name": fault.name(), "kind": fault.kind().name() });
        if let Some(expects) = fault.expects() {
            told["expects"] = json!(expects.to_string());
        }
        if let Some(near) = fault.near() {
            told["near"] = json!(near);
        }
        told
    }

    fn answer(input: Input) -> Value {
        let names: Vec<String> = input.set.keys().cloned().collect();
        let secrets = EnvSecrets::from_vars(input.set);
        let mut from = Reader::new(&secrets);
        if input.given {
            from = from.given(names);
        }
        let read: Vec<(String, Result<Value, Fault>)> = input
            .ask
            .iter()
            .map(|ask| (ask.name.clone(), typed(&mut from, ask)))
            .collect();
        let misspelt: Vec<Value> = from
            .misspelt()
            .iter()
            .map(|one| json!([one.asked(), one.given()]))
            .collect();
        let finished = from.finish(|| {
            read.into_iter()
                .map(|(name, setting)| Ok((name, setting?)))
                .collect::<Result<Map<String, Value>, Fault>>()
        });
        let mut answer = match finished {
            Ok(settings) => json!({ "settings": settings }),
            Err(error) => json!({
                "faults": error.faults().iter().map(told).collect::<Vec<_>>(),
                "says": error.to_string(),
            }),
        };
        if !misspelt.is_empty() {
            answer["misspelt"] = json!(misspelt);
        }
        answer
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/settings"),
            "settings",
            |vector: Vector| {
                let input = serde_json::from_value(vector.input).unwrap();
                (vector.expect, json!({ "ok": answer(input) }))
            },
        )
        .unwrap();
        assert!(answered >= 20);
    }
}
