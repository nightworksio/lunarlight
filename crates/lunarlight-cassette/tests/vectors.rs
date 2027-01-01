//! The shared vectors of `vectors/cassette/`, answered by this crate, and its
//! schema held to the same answers.
//!
//! What a vector holds is in `vectors/cassette/README.md`, for every
//! implementation that reads them. The whole directory is read when the test
//! runs, so a vector added since the last build is answered, and none is left
//! out of a list.

#[cfg(test)]
#[path = "vectors/schema.rs"]
mod schema;

#[cfg(test)]
mod runner {
    use std::str::from_utf8;

    use lunarlight_cassette::{Body, Cassette, Ids, Limits, Matching, Replay, Scrub};
    use lunarlight_encoding::encode_base64;
    use lunarlight_http::{Http, Method, PathTemplate, Request, Response, TemplateError};
    use lunarlight_redact::{Redactor, Shape};
    use lunarlight_secret::{Secret, SecretText};
    use lunarlight_testkit::answered;
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Value, json};

    use crate::schema::refuses;

    /// `vectors/cassette/`, read when the test runs.
    const DIRECTORY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/cassette");

    /// The text of the cassette `input` holds or names, and whether it is a file.
    fn cassette(input: &Value) -> (String, bool) {
        match input["file"].as_str() {
            Some(file) => {
                let name = file.strip_prefix("../").unwrap();
                let files = lunarlight_testkit::vectors::files(DIRECTORY).unwrap();
                let (_, bytes) = files.into_iter().find(|(path, _)| path == name).unwrap();
                (String::from_utf8(bytes).unwrap(), true)
            }
            None => (input["cassette"].to_string(), false),
        }
    }

    fn body(body: &Body) -> Value {
        match body {
            Body::Omitted(why) => json!({ "omitted": why.name() }),
            Body::Held { bytes, scrubbed } => {
                let (form, held) = from_utf8(bytes).map_or_else(
                    |_| ("base64", encode_base64(bytes)),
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
                Err(failure) => ("failure", failure.name().into()),
            };
            let mut held = json!({
                "request": {
                    "method": request.method,
                    "url": request.url,
                    "headers": request.headers,
                    "body": body(&request.body),
                },
                kind: answer,
                "latency_ms": exchange.latency_ms,
            });
            if let Some(why) = exchange.unconnected {
                held["unconnected"] = why.name().into();
            }
            held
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

    /// The rules of `input` for which requests are the same, or why one
    /// of its path templates cannot be read.
    fn matching(input: &Value) -> Result<Matching, TemplateError> {
        let rules = &input["matching"];
        let mut matching = Matching::default();
        for template in texts(&rules["paths"]) {
            matching = matching.path(PathTemplate::new(template)?);
        }
        for name in texts(&rules["headers"]) {
            matching = matching.header(name);
        }
        if rules["query"].is_array() {
            matching = matching.query(&texts(&rules["query"]));
        }
        Ok(matching)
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

    /// What a scrub of the rules `given` makes of `cassette`: the shapes it
    /// names beside those that ship, the secrets it knows, and what it
    /// replaces, renumbers and keeps.
    fn scrubbed(given: &Value, cassette: &Cassette) -> Value {
        let mut shapes = Shape::standard().unwrap();
        for shape in given["shapes"].as_array().into_iter().flatten() {
            let name = shape["name"].as_str().unwrap();
            shapes.push(match shape["after"].as_str() {
                Some(prefix) => Shape::segment_after(name, prefix).unwrap(),
                None => Shape::new(name, shape["pattern"].as_str().unwrap()).unwrap(),
            });
        }
        let secrets = texts(&given["knowing"]).into_iter().map(Secret::new);
        let mut scrub = Scrub::default()
            .redacting(Redactor::builder().shapes(shapes))
            .knowing(secrets);
        for pair in given["replacing"].as_array().into_iter().flatten() {
            let [from, to] = texts(pair).try_into().unwrap();
            scrub = scrub.replacing(from, to);
        }
        let size = |value: &Value| usize::try_from(value.as_u64().unwrap()).unwrap();
        let ids = &given["renumbering"];
        if ids.is_object() {
            let digits = size(&ids["fewest"])..=size(&ids["most"]);
            scrub = scrub.renumbering(Ids::new(digits, ids["first"].as_u64().unwrap()));
        }
        for name in texts(&given["keeping"]) {
            scrub = scrub.keeping(name);
        }
        for name in texts(&given["showing"]) {
            scrub = scrub.showing(name);
        }
        if given["at_most"].is_u64() {
            scrub = scrub.at_most(size(&given["at_most"]));
        }
        match scrub.scrubbed(cassette) {
            Ok(scrubbed) => json!({ "ok": read(&scrubbed) }),
            Err(refused) => json!({ "error": refused.kind() }),
        }
    }

    fn replayed(input: &Value, cassette: Cassette) -> Value {
        let rules = match matching(input) {
            Ok(rules) => rules,
            Err(refused) => return json!({ "error": refused.kind() }),
        };
        let mut replay = Replay::new(cassette).matching(rules);
        if input["repeating"] == true {
            replay = replay.repeating();
        }
        if input["in_order"] == true {
            replay = replay.in_order();
        }
        let text = |response: Response| response.body.map(|body| String::from_utf8(body).unwrap());
        let mut unmatched = 0;
        let mut answers = Vec::new();
        for asked in input["requests"].as_array().unwrap() {
            let before = unmatched;
            let answer = answered(replay.send(request(asked))).unwrap();
            unmatched = replay
                .finish()
                .map_or_else(|strayed| strayed.unmatched().len(), |()| 0);
            answers.push(match answer {
                Ok(response) => {
                    // Each header as the cassette holds it, whatever the
                    // `http` rule would show of it.
                    let headers: Vec<(String, String)> = response
                        .headers
                        .iter()
                        .map(|(name, value)| (name.clone(), value.expose().as_str().to_owned()))
                        .collect();
                    json!({ "status": response.status, "headers": headers, "body": text(response) })
                }
                Err(_) if unmatched > before => Value::Null,
                Err(error) => json!({ "failure": error.unanswered().name() }),
            });
        }
        let unused = replay
            .finish()
            .map_or_else(|strayed| strayed.unused().to_vec(), |()| vec![]);
        let unused: Vec<usize> = unused.into_iter().map(|(index, _)| index).collect();
        json!({ "ok": { "answers": answers, "unmatched": unmatched, "unused": unused } })
    }

    #[test]
    fn every_vector_is_answered() {
        let answered = lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/cassette"),
            "cassette",
            |vector: Vector| {
                let (case, input) = (&vector.case, &vector.input);
                let (text, is_file) = cassette(input);
                let limits = input["limits"]["bytes"]
                    .as_u64()
                    .map_or_else(Limits::new, |bytes| {
                        Limits::new().bytes(usize::try_from(bytes).unwrap())
                    });
                let found = Cassette::from_json(&text, limits);
                // The schema says what a cassette is, and nothing of how long a
                // reader lets one be, so a vector that sets the limits is held
                // to neither it nor writing the file again.
                if input.get("limits").is_none() {
                    let refused = refuses(&serde_json::from_str(&text).unwrap());
                    assert_eq!(found.is_err(), refused, "{case} by the schema");
                    if is_file {
                        assert_eq!(found.clone().unwrap().to_json().unwrap(), text, "{case}");
                    }
                }
                let answer = match found {
                    Err(error) => match error.meant() {
                        Some(meant) => json!({ "error": error.kind(), "meant": meant }),
                        None => json!({ "error": error.kind() }),
                    },
                    Ok(cassette) if input["requests"].is_array() => replayed(input, cassette),
                    Ok(cassette) if input["scrub"].is_object() => {
                        scrubbed(&input["scrub"], &cassette)
                    }
                    Ok(cassette) => json!({ "ok": read(&cassette) }),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
        assert!(answered > 50, "the vectors are read");
    }
}
