//! The shared vectors of `vectors/client/`, run through this crate.
//!
//! # The shape of a vector
//!
//! `answer/…`: `input` is an answer, `{ "status", "headers", "body" }`, each
//! header `[name, value]` and the body a text, and may have `or`, a status
//! beside success that the question reads too.
//!
//! `expect` is `{ "ok": { "answer" } }`, the JSON a success is read as, or
//! `{ "ok": { "other" } }`, the JSON of the status beside. A failure is
//! `{ "error" }`, its kind, with `problem`, the code or the kind of the
//! problem where one was read, and `retry_after`, the seconds to wait, where
//! the service names them.

#[cfg(test)]
mod runner {
    use lunarlight_client::{Ask, Client, ClientError, Either};
    use lunarlight_http::{Base, Headers, Method, Plain, Response};
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{ScriptedHttp, answered};
    use serde::Deserialize;
    use serde_json::{Map, Value, json};

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        status: u16,
        headers: Vec<(String, String)>,
        body: String,
        or: Option<u16>,
    }

    /// What a failure expects.
    fn failed(error: &ClientError) -> Value {
        let mut expect = Map::new();
        expect.insert("error".to_owned(), json!(error.kind()));
        let named = error
            .problem()
            .and_then(|problem| problem.code().or(problem.kind()));
        if let Some(named) = named {
            expect.insert("problem".to_owned(), json!(named));
        }
        if let Some(wait) = error.retry_after() {
            expect.insert("retry_after".to_owned(), json!(wait.as_secs()));
        }
        Value::Object(expect)
    }

    fn answer(input: Input) -> Value {
        let url = "https://notes.example/api";
        let response = Response::new(input.status, Headers::received(input.headers), input.body);
        let http = ScriptedHttp::default().answering(Method::Get, url, response);
        let base = Base::new("https://notes.example", Plain::Refused).unwrap();
        let client = Client::new(&http, base);
        let ask = Ask::get("/api").reads::<Value>();
        let read = match input.or {
            Some(status) => answered(client.ask(ask.or::<Value>(status))).unwrap(),
            None => answered(client.ask(ask)).unwrap().map(Either::Answer),
        };
        http.finish().unwrap();
        match read {
            Ok(Either::Answer(answer)) => json!({ "ok": { "answer": answer } }),
            Ok(Either::Other(other)) => json!({ "ok": { "other": other } }),
            Err(error) => failed(&error),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/client"),
            "client",
            |vector: Vector<Input>| (vector.expect, answer(vector.input)),
        )
        .unwrap();
        assert!(answered >= 12);
    }
}
