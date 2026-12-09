//! The shared vectors of `vectors/llm/`, run through this crate.
//!
//! The shapes of a case are written in `vectors/llm/README.md`.

#[cfg(test)]
mod runner {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use lunarlight_http::{Headers, Response};
    use lunarlight_llm::{
        Api, Ask, ChatFormat, Error, Image, ImageType, Limits, Message, Provider, Schema,
    };
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::answer_every;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

    /// A vector, as `vectors/README.md` defines one.
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Vector {
        component: String,
        case: String,
        input: Json,
        expect: Json,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        provider: Option<String>,
        base: Option<String>,
        #[serde(default)]
        http: bool,
        key: Option<String>,
        key_header: Option<String>,
        chat_format: Option<String>,
        schema_told: Option<String>,
        limits: Option<Bounds>,
        ask: Option<Asked>,
        response: Option<Answered>,
        schema: Option<Json>,
        name: Option<String>,
        value: Option<Json>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        answer: Option<usize>,
        depth: Option<usize>,
        excerpt: Option<usize>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Asked {
        model: String,
        system: Option<String>,
        messages: Vec<Said>,
        schema: Json,
        name: Option<String>,
        max_tokens: u32,
        temperature: Option<f64>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Said {
        role: String,
        text: String,
        #[serde(default)]
        images: Vec<Pictured>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Pictured {
        #[serde(rename = "type")]
        kind: String,
        base64: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Answered {
        status: u16,
        #[serde(default)]
        headers: Vec<(String, String)>,
        body: Json,
    }

    /// The ask of an `answer/` case that writes none.
    fn asked() -> Asked {
        Asked {
            model: "test-model".to_owned(),
            system: None,
            messages: vec![Said {
                role: "user".to_owned(),
                text: "Hello".to_owned(),
                images: Vec::new(),
            }],
            schema: json!({
                "type": "object",
                "properties": { "answer": { "type": "string" } },
                "required": ["answer"],
                "additionalProperties": false
            }),
            name: None,
            max_tokens: 1024,
            temperature: None,
        }
    }

    fn schema(value: Json, name: Option<&str>) -> Result<Schema, Error> {
        let schema = Schema::new(value)?;
        match name {
            Some(name) => schema.named(name),
            None => Ok(schema),
        }
    }

    fn ask(asked: Asked) -> Result<Ask, Error> {
        let mut ask = Ask::new(
            asked.model,
            schema(asked.schema, asked.name.as_deref())?,
            asked.max_tokens,
        );
        if let Some(system) = asked.system {
            ask = ask.system(system);
        }
        if let Some(temperature) = asked.temperature {
            ask = ask.temperature(temperature);
        }
        for said in asked.messages {
            let mut message = match said.role.as_str() {
                "user" => Message::user(said.text),
                "model" => Message::model(said.text),
                other => panic!("no role {other}"),
            };
            for image in said.images {
                let kind = ImageType::ALL
                    .into_iter()
                    .find(|kind| kind.name() == image.kind)
                    .unwrap();
                message = message.image(Image::new(kind, STANDARD.decode(image.base64).unwrap()));
            }
            ask = ask.message(message);
        }
        Ok(ask)
    }

    fn api(input: &Input) -> Result<Api, Error> {
        let provider = input.provider.as_deref().unwrap();
        let provider = Provider::ALL
            .into_iter()
            .find(|known| known.name() == provider)
            .unwrap();
        let mut api = match provider {
            Provider::Anthropic => Api::anthropic(),
            Provider::OpenAi => Api::openai(),
            Provider::Gemini => Api::gemini(),
            Provider::Chat if input.http => Api::chat("https://chat.example/v1")?,
            Provider::Chat => {
                Api::chat(input.base.as_deref().unwrap_or("https://chat.example/v1"))?
            }
            _ => Api::bedrock(
                input
                    .base
                    .as_deref()
                    .unwrap_or("https://bedrock-runtime.us-east-1.amazonaws.com"),
            )?,
        };
        let moved = matches!(
            provider,
            Provider::Anthropic | Provider::OpenAi | Provider::Gemini
        );
        api = match &input.base {
            Some(base) if input.http => api.at_allowing_http(base)?,
            Some(base) if moved => api.at(base)?,
            _ => api,
        };
        if let Some(key) = &input.key {
            api = api.key(Secret::new(key.clone()));
        }
        if let Some(header) = &input.key_header {
            api = api.key_header(header);
        }
        if let Some(format) = &input.chat_format {
            let format = ChatFormat::ALL
                .into_iter()
                .find(|known| known.name() == format)
                .unwrap();
            api = api.chat_format(format);
        }
        if let Some(told) = &input.schema_told {
            api = api.schema_told(told);
        }
        if let Some(bounds) = &input.limits {
            let mut limits = Limits::default();
            if let Some(answer) = bounds.answer {
                limits = limits.answer(answer);
            }
            if let Some(depth) = bounds.depth {
                limits = limits.depth(depth);
            }
            if let Some(excerpt) = bounds.excerpt {
                limits = limits.excerpt(excerpt);
            }
            api = api.limits(limits);
        }
        Ok(api)
    }

    fn response(answered: Answered) -> Response {
        let headers = Headers::received(answered.headers);
        match answered.body {
            Json::Null => Response::new(answered.status, headers, " ").within(0),
            Json::String(text) => Response::new(answered.status, headers, text),
            body => Response::new(answered.status, headers, body.to_string()),
        }
    }

    fn answer(case: &str, mut input: Input) -> Result<Json, Error> {
        match case.split('/').next() {
            Some("request") => {
                let ask = ask(input.ask.take().unwrap())?;
                let call = api(&input)?.call(&ask)?;
                let request = call.request();
                let headers: Vec<String> = request
                    .headers
                    .iter()
                    .map(|(name, value)| format!("{name}: {}", value.expose().as_str()))
                    .collect();
                let body: Json = serde_json::from_slice(&request.body).unwrap();
                Ok(json!({
                    "method": request.method.as_str(),
                    "url": request.url.expose().as_str(),
                    "headers": headers,
                    "body": body,
                }))
            }
            Some("answer") => {
                let ask = ask(input.ask.take().unwrap_or_else(asked))?;
                let call = api(&input)?.call(&ask)?;
                let answer = call.read(&response(input.response.take().unwrap()))?;
                Ok(json!({
                    "value": answer.value(),
                    "usage": answer.usage().map(|usage| json!({ "input": usage.input, "output": usage.output })),
                    "stop": answer.stop(),
                    "model": answer.model(),
                }))
            }
            Some("schema") => {
                schema(input.schema.take().unwrap(), input.name.as_deref())?;
                Ok(json!(true))
            }
            Some("check") => {
                let schema = schema(input.schema.take().unwrap(), None)?;
                schema.check(&input.value.take().unwrap())?;
                Ok(json!(true))
            }
            _ => panic!("{case}: no such kind of case"),
        }
    }

    /// An error as a vector expects it: its kind, and the places it names,
    /// the root's pointer, which is empty, left out, as a place is never
    /// empty.
    fn refused(error: &Error) -> Json {
        let mut expected = json!({ "error": error.kind() });
        if let Some(wait) = error.wait() {
            expected["wait_ms"] = json!(u64::try_from(wait.as_millis()).unwrap());
        }
        if let Some(at) = error.at().filter(|at| !at.is_empty()) {
            expected["at"] = json!(at);
        }
        if let Some(keyword) = error.keyword() {
            expected["keyword"] = json!(keyword);
        }
        expected
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        let cases = lunarlight_testkit::vectors::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../vectors/llm"
        ))
        .unwrap()
        .into_iter()
        .map(|(path, text)| (path.clone(), (path, text)));
        answer_every(cases, |(path, text)| {
            let vector: Vector = serde_json::from_str(&text).unwrap();
            assert_eq!(vector.component, "llm");
            assert_eq!(vector.case, path);
            let input: Input = serde_json::from_value(vector.input).unwrap();
            let answer = match answer(&vector.case, input) {
                Ok(answer) => json!({ "ok": answer }),
                Err(error) => refused(&error),
            };
            (vector.expect, answer)
        })
        .unwrap();
    }
}
