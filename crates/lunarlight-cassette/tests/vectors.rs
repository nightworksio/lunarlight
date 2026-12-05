//! The shared vectors of `vectors/cassette/`, answered by this crate, and its
//! schema held to the same answers.
//!
//! What a vector holds is in `vectors/cassette/README.md`, for every
//! implementation that reads them. The whole directory is built into the test,
//! because a component reads no file and a list would leave one out.

#[cfg(test)]
#[path = "vectors/schema.rs"]
mod schema;

#[cfg(test)]
mod runner {
    use std::future::Future;
    use std::path::Path;
    use std::pin::pin;
    use std::str::from_utf8;
    use std::task::{Context, Poll, Waker};

    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use include_dir::{Dir, DirEntry, File, include_dir};
    use lunarlight_cassette::{Body, Cassette, Matching, Replay};
    use lunarlight_http::{Http, Method, Request, Response};
    use lunarlight_secret::SecretText;
    use serde_json::{Value, json};

    use crate::schema::refuses;

    static VECTORS: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../vectors/cassette");

    /// Every vector under `directory`.
    fn files(directory: &'static Dir) -> Vec<&'static File<'static>> {
        directory
            .entries()
            .iter()
            .flat_map(|entry| match entry {
                DirEntry::Dir(directory) => files(directory),
                DirEntry::File(file) => vec![file],
            })
            .filter(|file| file.path().extension().is_some_and(|kind| kind == "json"))
            .collect()
    }

    /// The text of the cassette `input` holds or names, and whether it is a file.
    fn cassette(input: &Value) -> (String, bool) {
        match input["file"].as_str() {
            Some(file) => {
                let path = Path::new(file.strip_prefix("../").unwrap());
                let file = VECTORS.get_file(path).unwrap();
                (file.contents_utf8().unwrap().to_owned(), true)
            }
            None => (input["cassette"].to_string(), false),
        }
    }

    fn body(body: &Body) -> Value {
        match body {
            Body::Omitted(why) => json!({ "omitted": why.kind() }),
            Body::Held { bytes, scrubbed } => {
                let (form, held) = from_utf8(bytes).map_or_else(
                    |_| ("base64", STANDARD.encode(bytes)),
                    |text| ("text", text.to_owned()),
                );
                json!({ form: held, "scrubbed": scrubbed })
            }
        }
    }

    fn read(cassette: &Cassette) -> Value {
        let exchanges = cassette.exchanges.iter().map(|exchange| {
            let request = &exchange.request;
            let (kind, answer) = match &exchange.answer {
                Ok(response) => (
                    "response",
                    json!({
                        "status": response.status,
                        "headers": response.headers,
                        "body": body(&response.body),
                    }),
                ),
                Err(failure) => ("failure", failure.kind().into()),
            };
            json!({
                "request": {
                    "method": request.method,
                    "url": request.url,
                    "headers": request.headers,
                    "body": body(&request.body),
                },
                kind: answer,
                "latency_ms": exchange.latency_ms,
            })
        });
        json!({
            "recorded_at": cassette.recorded_at.map(|at| at.to_string()),
            "exchanges": exchanges.collect::<Vec<_>>(),
        })
    }

    fn texts(list: &Value) -> Vec<&str> {
        let items = list.as_array().into_iter().flatten();
        items.map(|item| item.as_str().unwrap()).collect()
    }

    fn matching(input: &Value) -> Matching {
        let rules = &input["matching"];
        let mut matching = Matching::default();
        for template in texts(&rules["paths"]) {
            matching = matching.path(template);
        }
        for name in texts(&rules["headers"]) {
            matching = matching.header(name);
        }
        if rules["query"].is_array() {
            matching = matching.query(&texts(&rules["query"]));
        }
        matching
    }

    fn request(asked: &Value) -> Request {
        let text = |name: &str| asked[name].as_str().unwrap();
        let method = [Method::Get, Method::Post]
            .into_iter()
            .find(|method| method.as_str() == text("method"))
            .unwrap();
        let mut request = Request::new(method, text("url").into()).body(text("body"));
        for header in asked["headers"].as_array().unwrap() {
            let [name, value] = texts(header).try_into().unwrap();
            request = request.header(name, SecretText::plain(value));
        }
        request
    }

    fn answered<F: Future>(future: F) -> F::Output {
        match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
            Poll::Ready(output) => output,
            Poll::Pending => panic!("a replay answers at once"),
        }
    }

    fn replayed(input: &Value, cassette: Cassette) -> Value {
        let mut replay = Replay::new(cassette).matching(matching(input));
        if input["repeating"] == true {
            replay = replay.repeating();
        }
        let text = |response: Response| response.body.map(|body| String::from_utf8(body).unwrap());
        let mut unmatched = 0;
        let mut answers = Vec::new();
        for asked in input["requests"].as_array().unwrap() {
            let before = unmatched;
            let answer = answered(replay.send(request(asked)));
            unmatched = replay
                .finish()
                .map_or_else(|strayed| strayed.unmatched.len(), |()| 0);
            answers.push(match answer {
                Ok(response) => json!({ "status": response.status, "body": text(response) }),
                Err(_) if unmatched > before => Value::Null,
                Err(error) => json!({ "failure": error.unanswered().kind() }),
            });
        }
        let unused = replay
            .finish()
            .map_or_else(|strayed| strayed.unused, |()| vec![]);
        let unused: Vec<usize> = unused.into_iter().map(|(index, _)| index).collect();
        json!({ "answers": answers, "unmatched": unmatched, "unused": unused })
    }

    #[test]
    fn every_vector_is_answered() {
        let files = files(&VECTORS);
        assert!(files.len() > 50, "the vectors are built in");
        for file in files {
            let case = file.path().display();
            let vector: Value = serde_json::from_str(file.contents_utf8().unwrap()).unwrap();
            let input = &vector["input"];
            let (text, is_file) = cassette(input);
            let found = Cassette::from_json(&text);
            let refused = refuses(&serde_json::from_str(&text).unwrap());
            assert_eq!(found.is_err(), refused, "{case} by the schema");
            if is_file {
                assert_eq!(found.clone().unwrap().to_json().unwrap(), text, "{case}");
            }
            let answer = match found {
                Err(error) => json!({ "error": error.kind() }),
                Ok(cassette) if input["requests"].is_array() => {
                    json!({ "ok": replayed(input, cassette) })
                }
                Ok(cassette) => json!({ "ok": read(&cassette) }),
            };
            assert_eq!(answer, vector["expect"], "{case}");
        }
    }
}
