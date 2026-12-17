//! The shared vectors of `vectors/llm/`, run through this crate.
//!
//! The shapes of a case are written in `vectors/llm/README.md`.

#[cfg(test)]
mod runner {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use lunarlight_http::{Headers, Response};
    use lunarlight_llm::{
        Api, Ask, ChatFormat, Decision, Error, Image, ImageType, Judgement, Limits, Message,
        Provider, Question, QuestionType, Questions, Schema, Usage,
    };
    use lunarlight_secret::Secret;
    use lunarlight_testkit::vectors::Vector;
    use serde::Deserialize;
    use serde_json::{Value as Json, json};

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
        questions: Option<Polled>,
        answered: Option<Json>,
        usage: Option<Counted>,
        thrown: Option<String>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Polled {
        model: String,
        state: Json,
        questions: Vec<Posed>,
        #[serde(default)]
        images: Vec<Referred>,
        #[serde(default)]
        long_context: bool,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Posed {
        id: String,
        #[serde(rename = "type")]
        kind: String,
        instructions: Json,
        #[serde(default)]
        options: Vec<(String, Json)>,
        #[serde(default)]
        levels: Vec<Json>,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Referred {
        reference: String,
        #[serde(rename = "type")]
        kind: String,
        base64: String,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Counted {
        input: u64,
        output: u64,
    }

    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Bounds {
        answer: Option<usize>,
        depth: Option<usize>,
        excerpt: Option<usize>,
        steps: Option<usize>,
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
        most_bytes: Option<usize>,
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

    fn image(kind: &str, base64: &str) -> Image {
        let kind = ImageType::ALL
            .into_iter()
            .find(|known| known.name() == kind)
            .unwrap();
        Image::new(kind, STANDARD.decode(base64).unwrap())
    }

    fn questions(polled: Polled) -> Questions {
        let mut questions = Questions::new(polled.model, polled.state);
        for posed in polled.questions {
            let kind = QuestionType::ALL
                .into_iter()
                .find(|known| known.name() == posed.kind)
                .unwrap();
            let mut question = match kind {
                QuestionType::Noul => Question::noul(posed.instructions),
                QuestionType::Choice => Question::choice(posed.instructions),
                QuestionType::Score => Question::score(posed.instructions),
                _ => Question::locate(posed.instructions),
            };
            for (name, meaning) in posed.options {
                question = question.option(name, meaning);
            }
            for meaning in posed.levels {
                question = question.level(meaning);
            }
            questions = questions.question(posed.id, question);
        }
        for referred in polled.images {
            questions =
                questions.image(referred.reference, image(&referred.kind, &referred.base64));
        }
        if polled.long_context {
            questions = questions.long_context();
        }
        questions
    }

    /// A decision as a vector expects it: each answer in the shape
    /// `TypeSafe` writes it, its legend left out.
    fn decided(decision: &Decision) -> Json {
        let answers: serde_json::Map<String, Json> = decision
            .answers()
            .iter()
            .map(|(id, judgement)| {
                let written = match judgement {
                    Judgement::Noul { yes } => json!({ "type": "noul", "noul": yes }),
                    Judgement::Choice {
                        choice,
                        confidence,
                        probabilities,
                    } => json!({
                        "type": "choice", "choice": choice, "confidence": confidence,
                        "probabilities": probabilities,
                    }),
                    Judgement::Score {
                        score,
                        confidence,
                        probabilities,
                    } => json!({
                        "type": "score", "score": score, "confidence": confidence,
                        "probabilities": probabilities,
                    }),
                    Judgement::Box {
                        top,
                        bottom,
                        left,
                        right,
                        confidence,
                    } => json!({
                        "type": "box",
                        "box": { "top": top, "bottom": bottom, "left": left, "right": right },
                        "confidence": confidence,
                    }),
                    other => panic!("no judgement {other:?}"),
                };
                (id.clone(), written)
            })
            .collect();
        json!({
            "answers": answers,
            "usage": usage(decision.usage()),
            "model": decision.model(),
        })
    }

    fn usage(usage: Option<Usage>) -> Json {
        usage.map_or(
            Json::Null,
            |usage| json!({ "input": usage.input, "output": usage.output }),
        )
    }

    /// A request as a vector expects it.
    fn sent(request: &lunarlight_http::Request) -> Json {
        let headers: Vec<String> = request
            .headers
            .iter()
            .map(|(name, value)| format!("{name}: {}", value.expose().as_str()))
            .collect();
        let body: Json = serde_json::from_slice(&request.body).unwrap();
        json!({
            "method": request.method.as_str(),
            "url": request.url.expose().as_str(),
            "headers": headers,
            "body": body,
        })
    }

    /// What a host's binding answered, as its bytes: a text as it is, any
    /// other value as its compact JSON.
    fn bytes(answered: Json) -> Vec<u8> {
        match answered {
            Json::String(text) => text.into_bytes(),
            other => other.to_string().into_bytes(),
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
            for pictured in said.images {
                message = message.image(image(&pictured.kind, &pictured.base64));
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
            Provider::TypeSafe => Api::typesafe(),
            Provider::WorkersAi => Api::workers_ai(),
            Provider::Spin => Api::spin(),
            Provider::Chat => {
                let base = input.base.as_deref().unwrap_or("https://chat.example/v1");
                if input.http {
                    Api::chat_allowing_http(base)?
                } else {
                    Api::chat(base)?
                }
            }
            _ => {
                let base = input
                    .base
                    .as_deref()
                    .unwrap_or("https://bedrock-runtime.us-east-1.amazonaws.com");
                if input.http {
                    Api::bedrock_allowing_http(base)?
                } else {
                    Api::bedrock(base)?
                }
            }
        };
        let moved = !matches!(provider, Provider::Chat | Provider::Bedrock);
        api = match &input.base {
            Some(base) if moved && input.http => api.at_allowing_http(base)?,
            Some(base) if moved => api.at(base)?,
            _ => api,
        };
        if let Some(key) = &input.key {
            api = api.key(Secret::new(key.clone()))?;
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
            if let Some(steps) = bounds.steps {
                limits = limits.steps(steps);
            }
            api = api.limits(limits);
        }
        Ok(api)
    }

    fn response(answered: Answered) -> Response {
        let headers = Headers::received(answered.headers);
        match answered.body {
            Json::Null => Response {
                body: None,
                most: answered
                    .most_bytes
                    .expect("a body longer than is read names the most bytes read"),
                ..Response::new(answered.status, headers, "")
            },
            Json::String(text) => Response::new(answered.status, headers, text),
            body => Response::new(answered.status, headers, body.to_string()),
        }
    }

    /// Whether the case's provider is a model its host runs.
    fn bound(input: &Input) -> bool {
        matches!(input.provider.as_deref(), Some("workers-ai" | "spin"))
    }

    fn answer(case: &str, mut input: Input) -> Result<Json, Error> {
        match case.split('/').next() {
            Some("request") if input.questions.is_some() => {
                let questions = questions(input.questions.take().unwrap());
                Ok(sent(api(&input)?.decide(&questions)?.request()))
            }
            Some("request") if bound(&input) => {
                let ask = ask(input.ask.take().unwrap())?;
                let inference = api(&input)?.infer(&ask)?;
                Ok(match inference.inputs() {
                    Some(inputs) => json!({ "model": inference.model(), "inputs": inputs }),
                    None => json!({
                        "model": inference.model(),
                        "prompt": inference.prompt(),
                        "max_tokens": inference.most_tokens(),
                        "temperature": inference.temperature(),
                    }),
                })
            }
            Some("request") => {
                let ask = ask(input.ask.take().unwrap())?;
                Ok(sent(api(&input)?.call(&ask)?.request()))
            }
            Some("answer") if input.questions.is_some() => {
                let questions = questions(input.questions.take().unwrap());
                let decide = api(&input)?.decide(&questions)?;
                Ok(decided(
                    &decide.read(&response(input.response.take().unwrap()))?,
                ))
            }
            Some("answer") => {
                let ask = ask(input.ask.take().unwrap_or_else(asked))?;
                let answer = if bound(&input) {
                    let inference = api(&input)?.infer(&ask)?;
                    if let Some(thrown) = &input.thrown {
                        return Err(inference.failed(thrown));
                    }
                    let answered = bytes(input.answered.take().unwrap());
                    match &input.usage {
                        Some(counted) => inference.read_counted(
                            &answered,
                            Usage {
                                input: counted.input,
                                output: counted.output,
                            },
                        ),
                        None => inference.read(&answered),
                    }?
                } else {
                    api(&input)?
                        .call(&ask)?
                        .read(&response(input.response.take().unwrap()))?
                };
                Ok(json!({
                    "value": answer.value(),
                    "usage": usage(answer.usage()),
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

    /// An error as a vector expects it: its kind, the places it names,
    /// the root's pointer, which is empty, left out, as a place is never
    /// empty, and the most bytes that were read of an answer too long.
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
        if let Some(most) = error.most() {
            expected["most_bytes"] = json!(most);
        }
        expected
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/llm"),
            "llm",
            |vector: Vector| {
                let input: Input = serde_json::from_value(vector.input).unwrap();
                let answer = match answer(&vector.case, input) {
                    Ok(answer) => json!({ "ok": answer }),
                    Err(error) => refused(&error),
                };
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
