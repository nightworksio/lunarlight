//! `lunarlight_llm`'s reader takes any answer of any provider without
//! stopping the process.
//!
//! The first byte picks the provider, and for a chat server and Workers AI
//! how it was asked to hold the schema. The second picks the status from
//! those the providers answer with. The third picks a header the refusals
//! are read with: none, `Retry-After` or `x-amzn-ErrorType`, whose value is
//! the text up to the first newline; the rest is the body. For a model a
//! host runs, the second byte picks whether the rest is what its binding
//! handed back or what it threw.
//!
//! An answer meets the schema it was asked for, and a decision answers
//! every question asked as its kind, within the options it offered. An
//! error is a refusal of what came back, never of what was asked, has a
//! kind, quotes what the limits allow and what withholding the cut adds,
//! names a place made of the schema's property names, the questions' ids
//! and indexes alone, and keeps a stop that is a short word.

#![no_main]

use libfuzzer_sys::fuzz_target;
use lunarlight_http::{Headers, Response};
use lunarlight_llm::{
    Api, Ask, ChatFormat, Error, Judgement, Limits, Message, Question, QuestionType, Questions,
    Schema,
};
use serde_json::json;

/// The statuses the second byte picks from.
const STATUSES: [u16; 14] = [
    200, 201, 400, 401, 402, 403, 404, 408, 413, 424, 429, 500, 503, 529,
];

/// The most characters an error quotes here, small so that a body passes
/// it.
const EXCERPT: usize = 40;

/// The property names of the schema and the questions' ids, the only names
/// a place may hold.
const NAMES: [&str; 7] = [
    "priority", "labels", "score", "billing", "tone", "urgency", "where",
];

/// The options the choice offers.
const OPTIONS: [&str; 2] = ["angry", "calm"];

/// The headers the third byte picks from, beside none.
const HEADERS: [&str; 2] = ["Retry-After", "x-amzn-ErrorType"];

fn schema() -> Schema {
    Schema::new(json!({
        "type": "object",
        "properties": {
            "priority": { "type": ["string", "null"], "enum": ["high", "low", null] },
            "labels": { "type": "array", "items": { "type": "string" } },
            "score": { "anyOf": [{ "type": "integer" }, { "type": "boolean" }] }
        },
        "required": ["priority", "labels", "score"],
        "additionalProperties": false
    }))
    .unwrap()
}

fn limits() -> Limits {
    Limits::default().answer(1 << 16).depth(16).excerpt(EXCERPT)
}

fn questions() -> Questions {
    Questions::new("jev-1.14.0", "I was charged twice.")
        .question("billing", Question::noul("Is it about billing?"))
        .question(
            "tone",
            Question::choice("Which tone?")
                .option(OPTIONS[0], "Upset")
                .option(OPTIONS[1], "Neutral"),
        )
        .question(
            "urgency",
            Question::score("How urgent?")
                .level("Later")
                .level("Soon")
                .level("Now"),
        )
        .question("where", Question::locate("Find the charge."))
}

fn api(pick: u8) -> Api {
    let api = match pick % 7 {
        0 => Api::anthropic(),
        1 => Api::openai(),
        2 => Api::gemini(),
        3 => Api::bedrock("https://bedrock-runtime.us-east-1.amazonaws.com").unwrap(),
        4 => Api::chat("http://localhost:11434/v1").unwrap(),
        5 => Api::chat("http://localhost:11434/v1")
            .unwrap()
            .chat_format(ChatFormat::JsonObject),
        _ => Api::chat("http://localhost:11434/v1")
            .unwrap()
            .chat_format(ChatFormat::Told),
    };
    api.limits(limits())
}

/// Every probability, confidence and edge of `judgement` is from 0 to 1,
/// and a choice is one of its options.
fn holds(judgement: &Judgement) {
    let unit = |number: f64| assert!((0.0..=1.0).contains(&number), "{judgement:?}");
    match judgement {
        Judgement::Noul { yes } => unit(*yes),
        Judgement::Choice {
            choice,
            confidence,
            probabilities,
        } => {
            assert!(OPTIONS.contains(&choice.as_str()), "{choice}");
            unit(*confidence);
            for (name, probability) in probabilities {
                assert!(OPTIONS.contains(&name.as_str()), "{name}");
                unit(*probability);
            }
        }
        Judgement::Score {
            score,
            confidence,
            probabilities,
        } => {
            assert!((0.0..=2.0).contains(score), "{score}");
            unit(*confidence);
            for (level, probability) in probabilities {
                assert!(*level <= 2, "{level}");
                unit(*probability);
            }
        }
        Judgement::Box {
            top,
            bottom,
            left,
            right,
            confidence,
        } => {
            [*top, *bottom, *left, *right].into_iter().for_each(unit);
            confidence
                .into_iter()
                .for_each(|confidence| unit(*confidence));
        }
        other => panic!("no such judgement: {other:?}"),
    }
}

/// An error of what came back, as the head of this file says it is.
fn refusal(error: &Error) {
    assert!(!error.reason().unasked(), "{error}");
    let kind = error.kind();
    assert!(!kind.is_empty());
    assert!(
        kind.bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
    );
    // The cut is withheld again, which puts the marker in place of
    // a credential it holds, of one character at the least.
    if let Some(said) = error.said() {
        let most = EXCERPT.saturating_mul(1 + lunarlight_secret::REDACTED.chars().count());
        assert!(said.as_str().chars().count() <= most, "{said}");
    }
    assert_eq!(error.at().is_some(), error.keyword().is_some());
    for step in error.at().unwrap_or_default().split('/').skip(1) {
        let index = !step.is_empty() && step.bytes().all(|byte| byte.is_ascii_digit());
        assert!(
            index || NAMES.contains(&step),
            "`{step}` is no name of the schema"
        );
    }
    if let Some(stop) = error.stop() {
        assert!(stop.len() <= lunarlight_llm::MOST_STOP, "{stop}");
    }
    let _ = (
        error.to_string(),
        format!("{error:?}"),
        error.retry_after(),
        error.usage(),
    );
}

fuzz_target!(|data: &[u8]| {
    let [first, second, third, rest @ ..] = data else {
        return;
    };
    let ask = Ask::new("test-model", schema(), 64).message(Message::user("Hello"));
    let bound = match first % 11 {
        8 => Some(Api::workers_ai()),
        9 => Some(Api::workers_ai().chat_format(ChatFormat::Told)),
        10 => Some(Api::spin()),
        _ => None,
    };
    if let Some(bound) = bound {
        let inference = bound.limits(limits()).infer(&ask).unwrap();
        let read = if second % 2 == 0 {
            inference.read(rest)
        } else {
            Err(inference.failed(&String::from_utf8_lossy(rest)))
        };
        match read {
            Ok(answer) => assert!(schema().check(answer.value()).is_ok()),
            Err(error) => refusal(&error),
        }
        return;
    }
    let status = STATUSES[usize::from(*second) % STATUSES.len()];
    // A response's headers are held as they arrived, as a client holds them.
    let (headers, body) = match HEADERS.get(usize::from(*third) % 3) {
        Some(name) => {
            let split = rest
                .iter()
                .position(|byte| *byte == b'\n')
                .unwrap_or(rest.len());
            let (value, body) = rest.split_at(split);
            let value = String::from_utf8_lossy(value).into_owned();
            let headers = Headers::received([(*name, value)]);
            (headers, body.get(1..).unwrap_or_default())
        }
        None => (Headers::new(), rest),
    };
    let response = Response::new(status, headers, body);
    if first % 11 == 7 {
        let decide = Api::typesafe()
            .limits(limits())
            .decide(&questions())
            .unwrap();
        match decide.read(&response) {
            Ok(decision) => {
                let questions = questions();
                let asked: Vec<(&str, QuestionType)> = questions
                    .questions()
                    .iter()
                    .map(|(id, question)| (id.as_str(), question.kind()))
                    .collect();
                let answered: Vec<(&str, QuestionType)> = decision
                    .answers()
                    .iter()
                    .map(|(id, judgement)| (id.as_str(), judgement.kind()))
                    .collect();
                assert_eq!(asked.len(), answered.len());
                assert!(answered.iter().all(|answer| asked.contains(answer)));
                decision.answers().values().for_each(holds);
                let _ = (decision.usage(), decision.model());
            }
            Err(error) => refusal(&error),
        }
        return;
    }
    let call = api(*first).call(&ask).unwrap();
    match call.read(&response) {
        Ok(answer) => {
            assert!(
                schema().check(answer.value()).is_ok(),
                "{:?}",
                answer.value()
            );
            if let Some(stop) = answer.stop() {
                assert!(stop.len() <= lunarlight_llm::MOST_STOP, "{stop}");
            }
            let _ = (answer.usage(), answer.model());
        }
        Err(error) => refusal(&error),
    }
});
