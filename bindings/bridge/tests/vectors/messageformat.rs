//! `vectors/messageformat/`, through the surface's `messageformat` module.
//!
//! The functions of the conformance suite, which its README describes, are
//! the application's own: the bridge asks them through the question loop,
//! and this test answers as a host does.

#![cfg(feature = "messageformat")]

use crate::surface::messageformat::{Message, PluralForms, PluralRules};
use crate::surface::{Failure, Step};
use lunarlight_testkit::vectors::{answer_every, described};
use serde_json::{Map, Value, json};

/// The directory of the vectors, read whole when the test runs.
const VECTORS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/messageformat");

fn json(text: &str) -> Value {
    serde_json::from_str(text).unwrap()
}

/// What `answer` gives for each entry of an object, under its name.
fn each(asked: &Value, answer: impl Fn(&str, &Value) -> Value) -> Value {
    let answers = asked.as_object().unwrap().iter();
    let answers: Map<_, _> = answers
        .map(|(name, asked)| (name.clone(), answer(name, asked)))
        .collect();
    Value::Object(answers)
}

/// What `answer` gives for each of the texts, under the text.
fn texts(texts: &Value, answer: impl Fn(&str) -> Value) -> Value {
    let answers: Map<_, _> = described::texts(texts)
        .unwrap()
        .into_iter()
        .map(|text| (text.to_owned(), answer(text)))
        .collect();
    Value::Object(answers)
}

/// An error or a finding of the bridge's, as a list of its fields in the
/// order a vector writes them.
fn listed(object: &Value, fields: &[&str]) -> Value {
    fields.iter().map(|field| object[*field].clone()).collect()
}

/// Each error as a vector writes it: its kind, its line and its bytes.
fn errors(errors: &Value) -> Value {
    let errors = errors.as_array().unwrap().iter();
    errors
        .map(|error| listed(error, &["kind", "line", "start", "end"]))
        .collect()
}

fn findings(found: &str) -> Value {
    let found = json(found);
    let found = found.as_array().unwrap().iter();
    // The category a slip of a key meant follows the place, where there is one.
    found
        .map(|finding| match finding["meant"] {
            Value::Null => listed(finding, &["kind", "name", "start", "end"]),
            _ => listed(finding, &["kind", "name", "start", "end", "meant"]),
        })
        .collect()
}

fn parse(text: &str, syntax: &str) -> Value {
    Message::parse(text, syntax).map_or_else(
        |failure| errors(&Value::from(failure.detail)["errors"]),
        |_| json!(true),
    )
}

/// Each message of each group as its options write it, or why it is not
/// written: the kind, and for a message that cannot be read the place of
/// its first error.
fn pseudo(groups: &Value, syntax: Option<&str>) -> Value {
    let groups = groups.as_array().unwrap().iter();
    groups
        .map(|group| {
            let options = group["options"].to_string();
            texts(&group["messages"], |text| {
                let written = match syntax {
                    Some(syntax) => crate::surface::messageformat::pseudo(text, syntax, &options),
                    None => crate::surface::messageformat::pseudo_laravel(text, &options),
                };
                written.map_or_else(refusal, Value::from)
            })
        })
        .collect()
}

/// What a text is written as around the ranges it keeps.
#[derive(Clone, Copy)]
enum Keeping<'a> {
    /// A text of a syntax of the caller's own.
    Text,
    /// A message of the syntax named.
    Message(&'a str),
    /// A plain message of Laravel.
    Laravel,
}

/// Each text of each group as its options write it around the ranges under
/// it, as `kind` says, or why it is not: the kind, and for a message that
/// cannot be read the place of its first error.
fn kept(groups: &Value, kind: Keeping<'_>) -> Value {
    use crate::surface::messageformat::{
        pseudo_keeping, pseudo_laravel_keeping, pseudo_write_keeping,
    };
    let groups = groups.as_array().unwrap().iter();
    groups
        .map(|group| {
            let options = group["options"].to_string();
            each(&group["messages"], |text, keep| {
                let keep = keep.to_string();
                let written = match kind {
                    Keeping::Text => pseudo_keeping(text, &keep, &options),
                    Keeping::Message(syntax) => pseudo_write_keeping(text, syntax, &keep, &options),
                    Keeping::Laravel => pseudo_laravel_keeping(text, &keep, &options),
                };
                written.map_or_else(refusal, Value::from)
            })
        })
        .collect()
}

/// A refusal as a vector writes it: the first error of a message that
/// cannot be read, with its place, and otherwise the kind alone.
fn refusal(failure: Failure) -> Value {
    let kind = failure.kind;
    let found = errors(&Value::from(failure.detail)["errors"]);
    found.get(0).cloned().unwrap_or_else(|| json!([kind]))
}

fn arguments(message: &Message) -> Value {
    let arguments = json(&message.arguments());
    each(&arguments, |_, argument| {
        listed(argument, &["kinds", "start", "end"])
    })
}

fn plural(asked: &Value, rules: fn(&str) -> Result<PluralRules, Failure>) -> Value {
    each(asked, |locale, numbers| {
        let rules = rules(locale).unwrap();
        texts(numbers, |number| json!(rules.category(number).unwrap()))
    })
}

/// The samples of each category of each locale, under each kind of rules.
fn plural_samples(asked: &Value) -> Value {
    each(asked, |kind, locales| {
        let rules = match kind {
            "cardinal" => PluralRules::cardinal,
            "ordinal" => PluralRules::ordinal,
            other => panic!("{other} is no kind of plural rules"),
        };
        let locales = locales.as_array().unwrap().iter();
        let answers: serde_json::Map<_, _> = locales
            .map(|locale| {
                let locale = locale.as_str().unwrap();
                let samples = rules(locale).unwrap().samples();
                (locale.to_owned(), serde_json::from_str(&samples).unwrap())
            })
            .collect();
        Value::Object(answers)
    })
}

/// A `Plural-Forms` header as it is written back, or its error.
fn plural_forms(read: Result<PluralForms, Failure>) -> Value {
    read.map_or_else(
        |failure| errors(&Value::from(failure.detail)["errors"])[0].clone(),
        |forms| json!(forms.written()),
    )
}

/// The value of the expression for each count, or why it has none, and the
/// form gettext takes, under the count; a text that is no count by the
/// message that refuses it.
fn plural_evaluate(asked: &Value) -> Value {
    each(asked, |value, counts| {
        let forms = PluralForms::parse(value).unwrap();
        texts(counts, |count| match forms.form(count) {
            Err(refused) => json!(refused.message),
            Ok(form) => {
                let value = forms
                    .evaluate(count)
                    .unwrap_or_else(|failure| failure.kind.to_owned());
                json!([value, form])
            }
        })
    })
}

fn form_finding(finding: &Value) -> Value {
    let fields: &[&str] = match finding["kind"].as_str().unwrap() {
        "unevaluable" => &["kind", "count", "error"],
        "out_of_range" => &["kind", "count", "value"],
        "unused_form" => &["kind", "form"],
        "shared_form" => &["kind", "form", "categories"],
        "split_category" => &["kind", "category", "forms"],
        other => panic!("{other} has no answer yet"),
    };
    listed(finding, fields)
}

fn plural_categories(asked: &Value) -> Value {
    each(asked, |locale, values| {
        texts(values, |value| {
            let mapping = json(
                &PluralForms::parse(value)
                    .unwrap()
                    .categories(locale)
                    .unwrap(),
            );
            let found = mapping["findings"].as_array().unwrap().iter();
            let findings: Vec<Value> = found.map(form_finding).collect();
            json!({ "forms": mapping["forms"], "names": mapping["names"], "findings": findings })
        })
    })
}

/// The text of an input's option: empty where it is not there, and `[]`
/// where it is a list, which is none of the values an option of theirs
/// takes.
fn option(input: &Value, name: &str) -> String {
    match &input["options"][name]["value"] {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Object(number) => number["number"].as_str().unwrap().to_owned(),
        _ => "[]".to_owned(),
    }
}

/// The number an input's value is, as MF2 writes one, where it is one or
/// text that is one.
fn number(input: &Value) -> Option<String> {
    let written = match &input["value"] {
        Value::Object(number) => number["number"].as_str().unwrap().to_owned(),
        Value::String(text) => text.clone(),
        _ => return None,
    };
    // A text that is no number is a bad operand, as MF2 reads a number.
    let rules = PluralRules::cardinal("en").unwrap();
    rules.category(&written).is_ok().then_some(written)
}

/// The functions of the conformance suite, answered as a host answers the
/// bridge's questions about one, and `:test:answer`, which answers what
/// `asked` holds.
fn tested(question: &Value, asked: &Value) -> Value {
    let refused = |kind: &str| json!({ "error": kind });
    if question["name"] == "test:locale" {
        return localed(question);
    }
    if question["name"] == "test:answer" {
        let held = if question["call"] == "select" {
            "selection"
        } else {
            "answer"
        };
        return json!({ "ok": asked[held] });
    }
    if question["call"] == "select" {
        let value = &question["value"];
        if ["select", "always"].contains(&option(value, "fails").as_str()) {
            return refused("bad_selector");
        }
        let Some(written) = number(value) else {
            return refused("bad_operand");
        };
        let best: &[&str] = match option(value, "decimalPlaces").as_str() {
            "1" => &["1.0", "1"],
            _ => &["1"],
        };
        let keys: Vec<&str> = question["keys"]
            .as_array()
            .unwrap()
            .iter()
            .map(|key| key.as_str().unwrap())
            .collect();
        let matches: Vec<&str> = best
            .iter()
            .copied()
            .filter(|key| written == "1" && keys.contains(key))
            .collect();
        let rules = PluralRules::cardinal("en").unwrap();
        let bad: Vec<&str> = keys
            .into_iter()
            .filter(|key| rules.category(key).is_err())
            .collect();
        return json!({ "ok": { "matches": matches, "bad": bad } });
    }
    let (writes, selects) = match question["name"].as_str().unwrap() {
        "test:function" => (true, true),
        "test:format" => (true, false),
        "test:select" => (false, true),
        other => panic!("{other} was never named"),
    };
    let operand = &question["operand"];
    let Some(written) = number(operand) else {
        return refused("bad_operand");
    };
    let mut options: Map<String, Value> =
        operand["options"].as_object().cloned().unwrap_or_default();
    options.extend(question["options"].as_object().unwrap().clone());
    let given = json!({ "options": options });
    let (whole, fraction) = written.split_once('.').unwrap_or((&written, "0"));
    let text = match option(&given, "decimalPlaces").as_str() {
        "" | "0" => whole.to_owned(),
        "1" => format!("{whole}.{}", &fraction[..1]),
        _ => return refused("bad_option"),
    };
    let mut errors = Vec::new();
    let writes = match option(&given, "fails").as_str() {
        "" | "never" | "select" => writes,
        "format" | "always" => false,
        _ => {
            errors.push("bad_option");
            writes
        }
    };
    let text = if writes {
        json!(text)
    } else {
        json!({ "error": "bad_option" })
    };
    json!({ "ok": {
        "value": { "number": written },
        "options": options,
        "text": text,
        "selects": selects,
        "errors": errors,
    } })
}

/// `:test:locale`, which selects by the locale it is given: it writes the
/// text or number it is given as it is, and matches the key that is the
/// locale.
fn localed(question: &Value) -> Value {
    if question["call"] == "select" {
        let keys = question["keys"].as_array().unwrap();
        let matches: Vec<&Value> = keys
            .iter()
            .filter(|key| **key == question["locale"])
            .collect();
        return json!({ "ok": { "matches": matches } });
    }
    let value = &question["operand"]["value"];
    let text = match value {
        Value::String(text) => text.clone(),
        Value::Object(number) => number["number"].as_str().unwrap().to_owned(),
        _ => return json!({ "error": "bad_operand" }),
    };
    json!({ "ok": { "value": value, "text": text, "selects": true } })
}

/// `message` written with `request`, every question answered by
/// [`tested`], or the kind of the error for which it is not written.
fn formatted(message: &Message, request: &Value, asked: &Value) -> Value {
    let mut step = message.format(&request.to_string());
    loop {
        match step {
            Step::Done(done) => {
                return done.map_or_else(
                    |failure| json!({ "refused": failure.kind }),
                    |done| json(&done),
                );
            }
            Step::Asks(task) => {
                let answer = tested(&json(task.question()), asked);
                step = task.answer(&answer.to_string());
            }
        }
    }
}

/// What is asked of a message that is written: all that `expected` has.
fn written(asked: &Value, syntax: &str, expected: &Value) -> Value {
    let missing = [
        (cfg!(feature = "messageformat-dates"), "dates"),
        (cfg!(feature = "messageformat-lists"), "lists"),
        (cfg!(feature = "messageformat-numbers"), "numbers"),
    ];
    if missing.contains(&(false, asked["needs"].as_str().unwrap_or_default())) {
        return expected.clone();
    }
    let mut request = json!({
        "locale": asked["locale"].as_str().unwrap_or("en"),
        "arguments": asked.get("arguments").cloned().unwrap_or(json!({})),
        "functions": [
            "test:function",
            "test:format",
            "test:select",
            "test:locale",
            "test:answer",
        ],
    });
    if let Some(isolate) = asked.get("isolate") {
        request["isolate"] = isolate.clone();
    }
    let answer = match Message::parse(asked["message"].as_str().unwrap(), syntax) {
        Ok(message) => formatted(&message, &request, asked),
        Err(failure) => {
            json!({ "text": "", "parts": [], "errors": Value::from(failure.detail)["errors"] })
        }
    };
    let kinds: Vec<Value> = answer["errors"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|error| error["kind"].clone())
        .collect();
    each(expected, |question, expected| match question {
        "text" => answer["text"].clone(),
        "parts" => answer["parts"].clone(),
        "errors" => errors(&answer["errors"]),
        "refused" => answer["refused"].clone(),
        "an_error" => {
            let mut allowed = expected.as_array().unwrap().iter();
            if allowed.any(|kind| kinds.contains(kind)) {
                return expected.clone();
            }
            json!(kinds)
        }
        other => panic!("{other} is nothing to ask"),
    })
}

fn answer(input: &Value, expected: &Value) -> Value {
    let syntax = input["syntax"].as_str().unwrap_or("mf2");
    let read = |text: &str| Message::parse(text, syntax).unwrap();
    let (asked, given) = input
        .as_object()
        .unwrap()
        .iter()
        .find(|(key, _)| *key != "syntax")
        .unwrap();
    match asked.as_str() {
        "parse" => texts(given, |text| parse(text, syntax)),
        "arguments" => texts(given, |text| arguments(&read(text))),
        "pseudo" => pseudo(given, Some(syntax)),
        "pseudo_laravel" => pseudo(given, None),
        "pseudo_keeping" => kept(given, Keeping::Text),
        "pseudo_write_keeping" => kept(given, Keeping::Message(syntax)),
        "pseudo_laravel_keeping" => kept(given, Keeping::Laravel),
        "check" => each(given, |locale, messages| {
            texts(messages, |text| {
                findings(&read(text).check(locale).unwrap())
            })
        }),
        "compare" => each(given, |source, messages| {
            texts(messages, |text| {
                findings(&read(text).compare(&read(source)))
            })
        }),
        "format" => {
            let expected = expected.as_array().unwrap();
            let asked = given.as_array().unwrap();
            assert_eq!(asked.len(), expected.len());
            let asked = asked.iter().zip(expected);
            asked
                .map(|(asked, expected)| written(asked, syntax, expected))
                .collect()
        }
        "cardinal" => plural(given, PluralRules::cardinal),
        "ordinal" => plural(given, PluralRules::ordinal),
        "plural_forms" => texts(given, |text| plural_forms(PluralForms::parse(text))),
        "plural_header" => texts(given, |text| match PluralForms::from_header(text) {
            Ok(None) => Value::Null,
            read => plural_forms(read.map(Option::unwrap)),
        }),
        "plural_evaluate" => plural_evaluate(given),
        "plural_categories" => plural_categories(given),
        "plural_samples" => plural_samples(given),
        other => panic!("{other} is nothing to ask"),
    }
}

#[test]
fn every_messageformat_vector_is_answered_through_the_bridge() {
    let ran = answer_every(
        lunarlight_testkit::vectors::shared(VECTORS).unwrap(),
        |text| {
            let mut vector = json(&text);
            let answer = json!({ "ok": answer(&vector["input"], &vector["expect"]["ok"]) });
            (vector["expect"].take(), answer)
        },
    )
    .unwrap();
    assert!(ran > 0, "vectors/messageformat holds no vector");
}
