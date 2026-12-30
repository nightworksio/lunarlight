use lunarlight_http::{Headers, Method, UnansweredKind};
use lunarlight_secret::Secret;
use lunarlight_testkit::{ScriptedHttp, answered};

use super::*;
use lunarlight_http::run;

fn questions() -> Questions {
    Questions::new("jev-latest", "I was charged twice: password=hunter2")
        .question("billing", Question::noul("Is this message about billing?"))
        .question(
            "tone",
            Question::choice("What is the tone?")
                .option("angry", "Upset")
                .option("calm", "Neutral"),
        )
        .question(
            "urgency",
            Question::score("How urgent?").level("Later").level("Now"),
        )
        .question("where", Question::locate("Find the charge."))
}

fn api() -> Api {
    Api::typesafe()
        .key(Secret::new("test-key-not-shown".to_owned()))
        .unwrap()
}

fn reply() -> Value {
    json!({
        "model": "jev-1.14.0",
        "answers": {
            "billing": { "type": "noul", "noul": 0.98 },
            "tone": {
                "type": "choice", "choice": "calm", "confidence": 0.7,
                "probabilities": { "angry": 0.2, "calm": 0.8 }
            },
            "urgency": {
                "type": "score", "score": 0.4, "confidence": 0.6,
                "legend": { "0": "Later", "1": "Now" },
                "probabilities": { "0": 0.6, "1": 0.4 }
            },
            "where": {
                "type": "box",
                "box": { "top": 0.1, "bottom": 0.5, "left": 0.2, "right": 0.9 },
                "confidence": null
            }
        },
        "usage": { "input_tokens": 120, "output_tokens": 12 }
    })
}

#[test]
fn questions_are_run_through_any_client_and_read_as_one_decision() {
    let decide = api().decide(&questions()).unwrap();
    let http = ScriptedHttp::default().answering(
        Method::Post,
        "https://api.typesafe.ai/v1/systemone",
        Response::new(200, Headers::new(), reply().to_string()),
    );
    let decision = answered(run(decide, &http)).unwrap().unwrap();
    http.finish().unwrap();
    assert_eq!(decision.model(), Some("jev-1.14.0"));
    assert_eq!(
        decision.usage(),
        Some(Usage {
            input: 120,
            output: 12
        })
    );
    assert_eq!(decision.answers().len(), 4);
    assert_eq!(
        decision.answer("billing"),
        Some(&Judgement::Noul { yes: 0.98 })
    );
    assert_eq!(
        decision.answer("tone"),
        Some(&Judgement::Choice {
            choice: "calm".to_owned(),
            confidence: 0.7,
            probabilities: [("angry".to_owned(), 0.2), ("calm".to_owned(), 0.8)].into(),
        })
    );
    assert_eq!(
        decision.answer("urgency"),
        Some(&Judgement::Score {
            score: 0.4,
            confidence: 0.6,
            probabilities: [(0, 0.6), (1, 0.4)].into(),
        })
    );
    assert_eq!(
        decision.answer("where"),
        Some(&Judgement::Box {
            top: 0.1,
            bottom: 0.5,
            left: 0.2,
            right: 0.9,
            confidence: None,
        })
    );
    assert_eq!(decision.answer("nothing"), None);
    let kinds: Vec<QuestionType> = decision.answers().values().map(Judgement::kind).collect();
    assert_eq!(
        kinds,
        [
            QuestionType::Noul,
            QuestionType::Choice,
            QuestionType::Score,
            QuestionType::Box
        ]
    );
}

#[test]
fn nothing_answering_is_the_decision_s_own_error() {
    let decide = api().decide(&questions()).unwrap();
    let http = ScriptedHttp::default().failing(
        Method::Post,
        "https://api.typesafe.ai/v1/systemone",
        UnansweredKind::TimedOut,
    );
    let error = answered(run(decide, &http)).unwrap().unwrap_err();
    assert_eq!(error.reason(), Kind::Unanswered(UnansweredKind::TimedOut));
    http.finish().unwrap();
}

#[test]
fn a_request_shows_no_key_and_no_state() {
    let decide = api().decide(&questions()).unwrap();
    let shown = format!("{decide:?}");
    assert!(!shown.contains("not-shown"), "{shown}");
    assert!(!shown.contains("hunter2"), "{shown}");
    assert_eq!(decide.request().most, Some(crate::MOST_ANSWER_BYTES));
}

#[test]
fn an_answer_off_its_question_keeps_what_it_cost() {
    let decide = api().decide(&questions()).unwrap();
    let mut answer = reply();
    answer["answers"]["tone"]["choice"] = json!("sad");
    let error = decide
        .read(&Response::new(200, Headers::new(), answer.to_string()))
        .unwrap_err();
    assert_eq!(
        (error.reason(), error.at(), error.keyword()),
        (Kind::OffSchema, Some("/tone"), Some("choice"))
    );
    assert_eq!(
        error.usage(),
        Some(Usage {
            input: 120,
            output: 12
        })
    );
    assert_eq!(error.said(), None);
}

#[test]
fn only_typesafe_is_asked_questions() {
    for api in [
        Api::anthropic(),
        Api::gemini(),
        Api::workers_ai(),
        Api::spin(),
        Api::chat("http://localhost:1/v1").unwrap(),
    ] {
        assert_eq!(
            api.decide(&questions()).unwrap_err().reason(),
            Kind::Unsupported,
            "{:?}",
            api.provider()
        );
    }
}

#[test]
fn a_level_is_named_by_its_place_in_decimal() {
    for (name, read) in [
        ("0", Some(0)),
        ("2", Some(2)),
        ("3", None),
        ("01", None),
        ("+1", None),
        ("", None),
        ("1.0", None),
    ] {
        assert_eq!(level(name, 2), read, "{name}");
    }
}

#[test]
fn a_choice_is_read_from_its_judgement_and_no_other_kind_is_one() {
    let probabilities: BTreeMap<String, f64> =
        [("angry".to_owned(), 0.2), ("calm".to_owned(), 0.8)].into();
    let judged = Judgement::Choice {
        choice: "calm".to_owned(),
        confidence: 0.7,
        probabilities: probabilities.clone(),
    };
    assert_eq!(
        judged.choice(),
        Some(Chosen {
            choice: "calm",
            confidence: 0.7,
            probabilities: &probabilities,
        })
    );
    for other in [
        Judgement::Noul { yes: 0.98 },
        Judgement::Score {
            score: 0.4,
            confidence: 0.6,
            probabilities: [(0, 0.6), (1, 0.4)].into(),
        },
        Judgement::Box {
            top: 0.1,
            bottom: 0.5,
            left: 0.2,
            right: 0.9,
            confidence: None,
        },
    ] {
        assert_eq!(other.choice(), None, "{other:?}");
    }
}
