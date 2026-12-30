//! The shared vectors of `vectors/tuf/`, run through this crate.
//!
//! # The shape of a vector
//!
//! Each case is a client of one repository that renews once for each of its
//! `steps`, with what it kept of the step before. `first` is the first root
//! as text, which the client is handed.
//!
//! A step holds `now`, the moment of the renewal; `files`, the text of each
//! file the repository serves from then on, by its address below the
//! repository's, `metadata/` or `targets/`, and `null` for one it serves no
//! more; and `targets`, the paths asked of the renewal. An address no step
//! named is answered with 404. Where `key_ids` is `"hashed"`, the client
//! takes a key under its hash alone; without it, under any id.
//!
//! `expect` is `{ "ok": [ … ] }`, an answer for each step: `{ "error",
//! "file" }`, the kind of the refusal and the file it is about, both by
//! name, or `{ "targets" }`, an object of each path asked, with `{ "text" }`
//! or such a refusal.
//!
//! The keys, the signatures and the canonical form were made in Node, by
//! code that shares nothing with this crate.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;
    use std::future::{Future, ready};
    use std::sync::Mutex;

    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_http::{Headers, Http, HttpError, Request, Response};
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{FakeKv, answered};
    use lunarlight_tuf::{Client, Error, Repository};
    use serde::Deserialize;
    use serde_json::{Map, Value as Json, json};

    const AT: &str = "https://tuf.example/";

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        first: String,
        #[serde(default)]
        key_ids: Option<String>,
        steps: Vec<Step>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Step {
        now: String,
        files: BTreeMap<String, Option<String>>,
        targets: Vec<String>,
    }

    /// The files the repository serves, by their addresses.
    #[derive(Default)]
    struct Served(Mutex<BTreeMap<String, Option<String>>>);

    impl Http for Served {
        fn send(
            &self,
            request: Request,
        ) -> impl Future<Output = Result<Response, HttpError>> + Send {
            let address = request.url.expose().to_string();
            let below = address.strip_prefix(AT).unwrap();
            let served = self.0.lock().unwrap();
            let answer = match served.get(below).cloned().flatten() {
                Some(text) => Response::new(200, Headers::new(), text),
                None => Response::new(404, Headers::new(), ""),
            };
            ready(Ok(answer.within(request.reads())))
        }
    }

    fn refused(error: &Error) -> Json {
        let file = error.file().map(lunarlight_tuf::File::name);
        json!({ "error": error.kind(), "file": file })
    }

    fn answer(input: &Input) -> Json {
        let (metadata, targets) = (format!("{AT}metadata"), format!("{AT}targets"));
        let mut repository = Repository::new(&metadata, &targets, input.first.as_bytes()).unwrap();
        match input.key_ids.as_deref() {
            None => {}
            Some("hashed") => repository = repository.only_hashed_key_ids().unwrap(),
            Some(other) => panic!("no key ids {other}"),
        }
        let (served, store) = (Served::default(), FakeKv::default());
        let client = Client::new(repository, &served, &store, RustCrypto::verifying());
        let steps = input.steps.iter().map(|step| {
            served.0.lock().unwrap().extend(step.files.clone());
            let renewed = answered(client.renew(step.now.parse().unwrap())).unwrap();
            let renewed = match renewed {
                Ok(renewed) => renewed,
                Err(error) => return refused(&error),
            };
            let targets = step.targets.iter().map(|path| {
                let found = match answered(renewed.target(path)).unwrap() {
                    Ok(bytes) => json!({ "text": String::from_utf8(bytes).unwrap() }),
                    Err(error) => refused(&error),
                };
                (path.clone(), found)
            });
            json!({ "targets": targets.collect::<Map<String, Json>>() })
        });
        json!({ "ok": steps.collect::<Vec<Json>>() })
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/tuf"),
            "tuf",
            |vector: Vector<Input>| (vector.expect, answer(&vector.input)),
        )
        .unwrap();
    }
}
