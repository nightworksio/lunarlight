use lunarlight_http::{Headers, Method, UnansweredKind};
use lunarlight_secret::Secret;
use lunarlight_testkit::{ScriptedHttp, answered};
use serde_json::{Value, json};

use super::*;
use crate::api::{Bounds, Limits};
use crate::text::Formality;
use lunarlight_http::run;

fn tag(text: &str) -> Tag {
    text.parse::<Tag>().unwrap()
}

fn key() -> Secret<String> {
    Secret::new("test-key-not-shown".to_owned())
}

fn deepl() -> Api {
    Api::deepl().key(key()).unwrap()
}

fn to_german(texts: &[&str]) -> Translate {
    Translate::new(tag("de"))
        .unwrap()
        .texts(texts.iter().map(|text| Text::from(*text)))
}

fn body(request: &Request) -> Value {
    serde_json::from_slice(&request.body).unwrap()
}

fn answer(body: &Value) -> Response {
    Response::new(200, Headers::new(), body.to_string())
}

#[test]
fn a_call_is_run_through_any_client_and_read_as_one_answer() {
    let call = deepl().call(&to_german(&["Hello"])).unwrap();
    assert_eq!(call.service(), Service::DeepL);
    let http = ScriptedHttp::default().answering(
        Method::Post,
        "https://api.deepl.com/v2/translate",
        answer(&json!({ "translations": [
            { "detected_source_language": "EN", "text": "Hallo", "billed_characters": 5 }
        ]})),
    );
    let translated = answered(run(call, &http)).unwrap().unwrap();
    assert_eq!(translated.billed(), Some(5));
    let [translation] = translated.translations() else {
        panic!("one translation");
    };
    assert_eq!(translation.text(), Ok("Hallo"));
    assert_eq!(translation.detected(), Some(&tag("en")));
    let taken = translated.into_translations();
    assert_eq!(
        taken.into_iter().next().map(Translation::into_text),
        Some(Ok("Hallo".to_owned()))
    );
    http.finish().unwrap();
}

#[test]
fn nothing_answering_is_the_call_s_own_error() {
    let call = deepl().call(&to_german(&["Hello"])).unwrap();
    let http = ScriptedHttp::default().failing(
        Method::Post,
        "https://api.deepl.com/v2/translate",
        UnansweredKind::TimedOut,
    );
    let error = answered(run(call, &http)).unwrap().unwrap_err();
    assert_eq!(error.reason(), Kind::Unanswered(UnansweredKind::TimedOut));
    http.finish().unwrap();
}

#[test]
fn a_text_whose_kept_part_is_lost_is_lost_alone() {
    let translate = Translate::new(tag("de"))
        .unwrap()
        .text(Text::new().translate("Hi ").keep("{n}"))
        .text("Bye");
    let call = deepl().call(&translate).unwrap();
    assert_eq!(body(call.request())["tag_handling"], "xml");
    let translated = call
        .read(&answer(&json!({ "translations": [
            { "text": "Hallo" }, { "text": "Tschüss" }
        ]})))
        .unwrap();
    let texts: Vec<_> = translated
        .translations()
        .iter()
        .map(Translation::text)
        .collect();
    assert_eq!(texts, [Err(MarkupError::Dropped), Ok("Tschüss")]);
    assert_eq!(translated.billed(), None);
}

#[test]
fn another_number_of_translations_than_texts_is_malformed() {
    let call = deepl().call(&to_german(&["a", "b"])).unwrap();
    let error = call
        .read(&answer(&json!({ "translations": [{ "text": "x" }] })))
        .unwrap_err();
    assert_eq!(error.reason(), Kind::Malformed);
}

#[test]
fn billed_characters_are_added_where_any_text_says() {
    let call = deepl().call(&to_german(&["a", "b", "c"])).unwrap();
    let translated = call
        .read(&answer(&json!({ "translations": [
            { "text": "x", "billed_characters": 2 },
            { "text": "y" },
            { "text": "z", "billed_characters": u64::MAX }
        ]})))
        .unwrap();
    assert_eq!(translated.billed(), Some(u64::MAX));
}

#[test]
fn what_a_service_cannot_hold_to_is_refused_before_anything_is_written() {
    let none = Translate::new(tag("de")).unwrap();
    assert_eq!(deepl().call(&none).unwrap_err().reason(), Kind::NoTexts);
    assert_eq!(deepl().batches(&none).unwrap_err().reason(), Kind::NoTexts);
    let formal = to_german(&["Hi"]).formality(Formality::More);
    assert_eq!(
        Api::azure().call(&formal).unwrap_err().reason(),
        Kind::Unsupported
    );
    assert!(deepl().call(&formal).is_ok());
    let preferred = to_german(&["Hi"]).formality(Formality::PreferMore);
    assert!(Api::azure().call(&preferred).is_ok());
    let glossary = to_german(&["Hi"]).glossary("terms").unwrap();
    assert_eq!(
        Api::azure().call(&glossary).unwrap_err().reason(),
        Kind::Unsupported
    );
    let global = Api::google("p", "global").unwrap();
    assert_eq!(
        global.call(&glossary).unwrap_err().reason(),
        Kind::Unsupported
    );
    let regional = Api::google("p", "us-central1").unwrap();
    assert!(regional.call(&glossary).is_ok());
    assert!(deepl().call(&glossary).is_ok());
}

#[test]
fn a_request_holds_to_each_bound_and_names_the_text_past_it() {
    let texts = to_german(&["Hello", "World"]);
    let refused = |bounds: Bounds| {
        let error = Api::azure().bounds(bounds).call(&texts).unwrap_err();
        (error.reason(), error.text())
    };
    assert_eq!(refused(Bounds::NONE.texts(1)), (Kind::TooMany, Some(1)));
    assert_eq!(
        refused(Bounds::NONE.characters(9)),
        (Kind::TooLarge, Some(1))
    );
    assert_eq!(
        refused(Bounds::NONE.text_characters(4)),
        (Kind::TooLarge, Some(0))
    );
    let empty = Api::azure().empty(&texts, false);
    assert_eq!(empty, 2);
    // Each item is `{"Text":"Hello"}`, 16 bytes, with a `,` between.
    assert_eq!(
        refused(Bounds::NONE.bytes(empty + 16 + 16)),
        (Kind::TooLarge, Some(1))
    );
    let held = Bounds::NONE
        .texts(2)
        .characters(10)
        .text_characters(5)
        .bytes(empty + 16 + 16 + 1);
    assert!(Api::azure().bounds(held).call(&texts).is_ok());
}

#[test]
fn texts_too_many_for_one_request_are_split_into_as_few_as_hold_them() {
    let texts = to_german(&["a", "b", "c", "d", "e"])
        .from(tag("en"))
        .unwrap()
        .context("letters");
    let api = Api::google_basic().bounds(Bounds::NONE.texts(2));
    let batches = api.batches(&texts).unwrap();
    let sizes: Vec<usize> = batches
        .iter()
        .map(|batch| batch.all_texts().len())
        .collect();
    assert_eq!(sizes, [2, 2, 1]);
    for batch in &batches {
        assert_eq!(batch.source(), Some(&tag("en")));
        assert_eq!(batch.in_context(), Some("letters"));
        assert!(api.call(batch).is_ok());
    }
    let one = Api::google_basic().batches(&texts).unwrap();
    assert_eq!(one.len(), 1);
    let alone = Api::azure()
        .bounds(Bounds::NONE.characters(3))
        .batches(&to_german(&["abc", "abcd"]))
        .unwrap_err();
    assert_eq!((alone.reason(), alone.text()), (Kind::TooLarge, Some(1)));
}

#[test]
fn a_batch_is_weighed_as_the_longer_of_its_two_bodies() {
    let marked = deepl().empty(&to_german(&["a"]), true);
    let plain = deepl().empty(&to_german(&["a"]), false);
    assert!(marked > plain);
    // Two texts of one letter fit where the body is the marked one.
    let bounds = Bounds::NONE.bytes(marked + 3 + 1 + 3);
    let batches = deepl()
        .bounds(bounds)
        .batches(&to_german(&["a", "b", "c"]))
        .unwrap();
    assert_eq!(batches.len(), 2);
}

#[test]
fn the_weight_of_a_text_is_its_code_points_and_its_item_s_bytes() {
    assert_eq!(weight(Service::DeepL, "é"), (1, 5));
    assert_eq!(weight(Service::Azure, "a"), (1, 13));
    assert_eq!(weight(Service::DeepL, "\""), (1, 5));
}

#[test]
fn a_load_starts_a_byte_short_of_its_empty_body() {
    let load = Load::new(Bounds::NONE, 0);
    assert_eq!(load.bytes, 0);
    let load = Load::new(Bounds::NONE, 10);
    assert_eq!(load.bytes, 9);
    let next = load.with(3, 4).unwrap();
    assert_eq!((next.texts, next.characters, next.bytes), (1, 3, 13));
}

#[test]
fn a_call_reads_within_its_api_s_limits() {
    let call = deepl()
        .limits(Limits::new().answer(5))
        .call(&to_german(&["a"]))
        .unwrap();
    let error = call
        .read(&answer(&json!({ "translations": [{ "text": "x" }] })))
        .unwrap_err();
    assert_eq!((error.reason(), error.most()), (Kind::TooLong, Some(5)));
}

#[test]
fn a_flow_starts_with_its_request() {
    let mut call = deepl().call(&to_german(&["a"])).unwrap();
    assert_eq!(call.start(), call.request().clone());
    let step = call
        .answer(answer(&json!({ "translations": [{ "text": "x" }] })))
        .unwrap();
    assert!(matches!(step, Step::Done(_)));
}
