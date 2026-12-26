//! The cases of `vectors/moth/hosts/files/`, which the hosts' shared suite
//! asks each host that keeps files, answered here by the test host over files
//! in memory. `lunarlight-moth`'s own `tests/vectors.rs` says what a case
//! holds.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use http::Request;
    use lunarlight_moth::{App, Response, TestHost};
    use lunarlight_moth_files::conformance::serving;
    use lunarlight_testkit::vectors::Vector;
    use lunarlight_testkit::{FakeFiles, answered};
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// A case's requests, sent in turn to one application.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Exchanges {
        exchanges: Vec<Exchange>,
        needs: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Exchange {
        method: String,
        path: String,
        #[serde(default)]
        headers: Vec<(String, String)>,
        #[serde(default)]
        body: String,
        #[serde(default)]
        reads: Vec<String>,
    }

    /// What a case expects of `response`: its status, its type and the
    /// headers it `reads`, and its kind or its body.
    fn read(response: &Response, reads: &[String]) -> Json {
        let text = |name: &str| {
            response
                .headers()
                .get(name)?
                .to_str()
                .ok()
                .map(str::to_owned)
        };
        let always = ["allow", "content-type", "vary"].map(str::to_owned);
        let names = always.iter().chain(reads);
        let headers: BTreeMap<&String, String> =
            names.filter_map(|name| Some((name, text(name)?))).collect();
        let mut answer = json!({ "status": response.status().as_u16(), "headers": headers });
        if text("content-type").as_deref() == Some("application/problem+json") {
            let document: Json = serde_json::from_slice(response.body()).unwrap();
            answer["kind"] = document["kind"].clone();
        } else {
            answer["body"] = json!(String::from_utf8(response.body().clone()).unwrap());
        }
        answer
    }

    fn hosted(input: Json) -> Json {
        let case: Exchanges = serde_json::from_value(input).unwrap();
        assert_eq!(case.needs, "files");
        let app = serving(App::new(()), FakeFiles::new()).unwrap();
        let host = answered(TestHost::start(app)).unwrap().unwrap();
        let answers = case.exchanges.into_iter().map(|exchange| {
            let mut request = Request::builder()
                .method(exchange.method.as_str())
                .uri(exchange.path)
                .header("host", "localhost");
            for (name, value) in &exchange.headers {
                request = request.header(name, value);
            }
            let request = request.body(exchange.body.into_bytes()).unwrap();
            read(&answered(host.answer(request)).unwrap(), &exchange.reads)
        });
        json!({ "ok": answers.collect::<Vec<Json>>() })
    }

    #[test]
    fn a_directory_is_served_as_the_vectors_say() {
        lunarlight_testkit::vectors::answer_vectors_with(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/moth"),
            "moth",
            |case, text| case.starts_with("hosts/files/").then_some(text),
            |vector: Vector| (vector.expect, hosted(vector.input)),
        )
        .unwrap();
    }
}
